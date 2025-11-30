use async_trait::async_trait;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, Mutex};
use webrtc_util::conn::Conn;

/// PacketConn adapta un UdpSocket compartido y un canal de recepción
/// para comportarse como una conexión orientada a streams (AsyncRead + AsyncWrite)
/// para un peer específico.
pub struct PacketConn {
    socket: Arc<UdpSocket>,
    remote_addr: SocketAddr,
    rx: Mutex<mpsc::Receiver<Vec<u8>>>,
    buffer: Mutex<Vec<u8>>,
}

impl PacketConn {
    pub fn new(
        socket: Arc<UdpSocket>,
        remote_addr: SocketAddr,
        rx: mpsc::Receiver<Vec<u8>>,
    ) -> Self {
        Self {
            socket,
            remote_addr,
            rx: Mutex::new(rx),
            buffer: Mutex::new(Vec::new()),
        }
    }
}

use webrtc_util::Error;

#[async_trait]
impl Conn for PacketConn {
    async fn connect(&self, _addr: SocketAddr) -> Result<(), Error> {
        Ok(())
    }

    async fn recv(&self, buf: &mut [u8]) -> Result<usize, Error> {
        let mut rx = self.rx.lock().await;

        {
            let mut internal_buf = self.buffer.lock().await;
            if !internal_buf.is_empty() {
                let len = std::cmp::min(buf.len(), internal_buf.len());
                buf[..len].copy_from_slice(&internal_buf[..len]);
                internal_buf.drain(0..len);
                return Ok(len);
            }
        }

        match rx.recv().await {
            Some(packet) => {
                let len = std::cmp::min(buf.len(), packet.len());
                buf[..len].copy_from_slice(&packet[..len]);

                if len < packet.len() {
                    let mut internal_buf = self.buffer.lock().await;
                    internal_buf.extend_from_slice(&packet[len..]);
                }

                Ok(len)
            }
            None => Err(Error::from(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Channel closed",
            ))),
        }
    }

    async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr), Error> {
        let n = self.recv(buf).await?;
        Ok((n, self.remote_addr))
    }

    async fn send(&self, buf: &[u8]) -> Result<usize, Error> {
        self.socket
            .send_to(buf, self.remote_addr)
            .await
            .map_err(Error::from)
    }

    async fn send_to(&self, buf: &[u8], target: SocketAddr) -> Result<usize, Error> {
        self.socket.send_to(buf, target).await.map_err(Error::from)
    }

    fn local_addr(&self) -> Result<SocketAddr, Error> {
        self.socket.local_addr().map_err(Error::from)
    }

    fn remote_addr(&self) -> Option<SocketAddr> {
        Some(self.remote_addr)
    }

    async fn close(&self) -> Result<(), Error> {
        Ok(())
    }
}

impl AsyncRead for PacketConn {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let rx = this.rx.get_mut();
        let buffer = this.buffer.get_mut();

        if !buffer.is_empty() {
            let len = std::cmp::min(buf.remaining(), buffer.len());
            buf.put_slice(&buffer[..len]);
            buffer.drain(0..len);
            return Poll::Ready(Ok(()));
        }

        match rx.poll_recv(cx) {
            Poll::Ready(Some(packet)) => {
                let len = std::cmp::min(buf.remaining(), packet.len());
                buf.put_slice(&packet[..len]);
                if len < packet.len() {
                    buffer.extend_from_slice(&packet[len..]);
                }
                Poll::Ready(Ok(()))
            }
            Poll::Ready(None) => Poll::Ready(Ok(())), // EOF
            Poll::Pending => Poll::Pending,
        }
    }
}

impl AsyncWrite for PacketConn {
    fn poll_write(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.socket.try_send_to(buf, self.remote_addr) {
            Ok(n) => Poll::Ready(Ok(n)),
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => Poll::Pending,
            Err(e) => Poll::Ready(Err(e)),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
