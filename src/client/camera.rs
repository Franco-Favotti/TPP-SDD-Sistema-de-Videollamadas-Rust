use image::{ImageBuffer, Rgb};
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};
use vpx_rs::YUVImageData;
use yuv::{
    rgb_to_yuv420, BufferStoreMut, YuvChromaSubsampling, YuvPlanarImageMut, YuvRange,
    YuvStandardMatrix,
};

use nokhwa::{query, Camera};
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};

pub struct VideoConfig {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,        // en bits/seg
    pub payload_size: usize, // tamaño del paylodad maximo
}

impl VideoConfig {
    pub const CLOCK_RATE: u32 = 90_000;

    /// Cuántos ticks RTP avanza cada frame
    #[inline]
    pub fn rtp_timestamp_step(&self) -> u32 {
        Self::CLOCK_RATE / self.fps
    }

    /// Duración del frame en ms (tomada del fps)
    #[inline]
    pub fn frame_duration_ms(&self) -> u64 {
        (1000 / self.fps) as u64
    }
}

pub const VIDEO_CONFIG: VideoConfig = VideoConfig {
    width: 640,
    height: 480,
    fps: 30,
    bitrate: 300_000,
    payload_size: 1400,
};

pub struct CameraController {
    pub running: Arc<Mutex<bool>>,
}

pub struct RgbFrame {
    pub buffer: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
    pub ssrc: Option<u32>,
}
impl CameraController {
    pub fn new() -> Self {
        Self {
            running: Arc::new(Mutex::new(false)),
        }
    }

    fn set_running(&self, value: bool) {
        if let Ok(mut r) = self.running.lock() {
            *r = value;
        }
    }

    pub fn start_camera(&self) {
        self.set_running(true);
        println!("[CAMERA] encendida");
    }

    pub fn stop_camera(&self) {
        self.set_running(false);
        println!("[CAMERA] apagada");
    }

    pub fn is_running(&self) -> bool {
        match self.running.lock() {
            Ok(r) => *r,
            Err(_) => {
                eprintln!("[CameraController] Error: mutex poisoned, devolviendo false");
                false
            }
        }
    }
}

impl Default for CameraController {
    fn default() -> Self {
        Self::new()
    }
}

fn try_camera(index: CameraIndex, resolution: Resolution) -> Option<Camera> {
    let formatos = [FrameFormat::MJPEG, FrameFormat::YUYV];

    for fmt in formatos.iter() {
        let camera_format = CameraFormat::new(resolution, *fmt, 30);
        let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(
            RequestedFormatType::Closest(camera_format),
        );

        match Camera::new(index.clone(), requested) {
            Ok(mut cam) => match cam.open_stream() {
                Ok(_) => {
                    println!("[OK] Cámara {:?} abierta con formato {:?}", index, fmt);
                    return Some(cam);
                }
                Err(e) => {
                    eprintln!(
                        "[WARN] No se pudo abrir el stream {:?} con formato {:?}: {:?}",
                        index, fmt, e
                    );
                }
            },
            Err(e) => {
                eprintln!(
                    "[WARN] No se pudo crear la cámara {:?} con formato {:?}: {:?}",
                    index, fmt, e
                );
            }
        }
    }

    match Camera::new(
        index.clone(),
        RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(RequestedFormatType::None),
    ) {
        Ok(mut cam) => match cam.open_stream() {
            Ok(_) => {
                println!("[OK] Cámara {:?} abierta con formato fallback", index);
                Some(cam)
            }
            Err(e) => {
                eprintln!(
                    "[ERROR] No se pudo abrir cámara {:?} en fallback: {:?}",
                    index, e
                );
                None
            }
        },
        Err(e) => {
            eprintln!(
                "[ERROR] No se pudo crear cámara {:?} en fallback: {:?}",
                index, e
            );
            None
        }
    }
}
pub fn rgb_to_i420(frame: &RgbFrame) -> Vec<u8> {
    let w = frame.width;
    let h = frame.height;
    let rgb = frame.buffer.clone();
    let stride = w * 3; // RGB interleaved stride

    let mut yuv = YuvPlanarImageMut::<u8>::alloc(w, h, YuvChromaSubsampling::Yuv420);

    rgb_to_yuv420(
        &mut yuv,
        &rgb,
        stride,
        YuvRange::Limited,
        YuvStandardMatrix::Bt601,
        yuv::YuvConversionMode::Balanced,
    )
    .unwrap();

    let mut out = Vec::with_capacity((w * h * 3 / 2) as usize);

    // Y plane
    match &yuv.y_plane {
        BufferStoreMut::Borrowed(slice) => out.extend_from_slice(slice),
        BufferStoreMut::Owned(vec) => out.extend_from_slice(vec),
    }

    // U plane
    match &yuv.u_plane {
        BufferStoreMut::Borrowed(slice) => out.extend_from_slice(slice),
        BufferStoreMut::Owned(vec) => out.extend_from_slice(vec),
    }

    // V plane
    match &yuv.v_plane {
        BufferStoreMut::Borrowed(slice) => out.extend_from_slice(slice),
        BufferStoreMut::Owned(vec) => out.extend_from_slice(vec),
    }

    out
}

pub fn i420_to_rgb_vpx(decoded: &YUVImageData<'_, u8>, ssrc: u32) -> RgbFrame {
    let planes = decoded.planes();

    let y_plane = planes.y;
    let y_stride = planes.y_stride();

    let (u_plane, u_stride, v_plane, v_stride) = match &planes.uv {
        vpx_rs::image::UVImagePlanes::Separate(uv_planes) => (
            uv_planes.u,
            uv_planes.u_stride(),
            uv_planes.v,
            uv_planes.v_stride(),
        ),
        _ => panic!("Formato UV no soportado (entrelazado)"),
    };

    // Conversión segura usize → u32
    let y_stride_u32 = y_stride as u32;
    let u_stride_u32 = u_stride as u32;
    let v_stride_u32 = v_stride as u32;

    let width = decoded.width() as u32;
    let height = decoded.height() as u32;

    let planar = yuv::YuvPlanarImage {
        y_plane,
        y_stride: y_stride_u32,
        u_plane,
        u_stride: u_stride_u32,
        v_plane,
        v_stride: v_stride_u32,
        width,
        height,
    };

    let mut rgb = vec![0u8; (width * height * 3) as usize];

    yuv::yuv420_to_rgb(
        &planar,
        &mut rgb,
        width * 3,
        yuv::YuvRange::Limited,
        yuv::YuvStandardMatrix::Bt601,
    )
    .expect("Error convirtiendo YUV a RGB");

    RgbFrame {
        buffer: rgb.into(),
        width,
        height,
        ssrc: Some(ssrc),
    }
}

pub fn start_camera(
    call_running: Arc<AtomicBool>,
    controller: Arc<CameraController>,
    rgb_tx_vp8: SyncSender<RgbFrame>,
    rgb_tx_ui: SyncSender<RgbFrame>,
    ssrc: u32,
) -> Result<(), Box<dyn Error>> {
    let cfg = VIDEO_CONFIG;
    let resolution = Resolution::new(cfg.width, cfg.height);

    let cameras = match query(ApiBackend::Video4Linux) {
        Ok(cam_list) => cam_list
            .into_iter()
            .filter(|info| matches!(info.index(), CameraIndex::Index(0)))
            .collect::<Vec<_>>(),
        Err(e) => {
            eprintln!("[ERROR] No se pudieron listar cámaras: {:?}", e);
            return Err(Box::new(e));
        }
    };

    if cameras.is_empty() {
        return Err("No se detectaron cámaras físicas disponibles".into());
    }

    let mut cam_ref: Option<Camera> = None;

    for info in cameras.into_iter() {
        let index = info.index();
        println!("Intentando abrir cámara con índice {:?}", index);

        if let Some(cam) = try_camera(index.clone(), resolution) {
            cam_ref = Some(cam);
            break;
        }
    }

    if cam_ref.is_none() {
        return Err("[CAMERA ERROR] no se pudo abrir ninguna camara".into());
    }

    while call_running.load(Ordering::SeqCst) {
        let cam_ref = cam_ref.as_mut().unwrap();

        let frame = if controller.is_running() {
            match cam_ref.frame() {
                Ok(f) => f.decode_image::<nokhwa::pixel_format::RgbFormat>().unwrap(),
                Err(_) => continue,
            }
        } else {
            ImageBuffer::from_fn(cfg.width, cfg.height, |_x, _y| Rgb([0, 0, 0]))
        };

        let raw = frame.as_raw().to_vec(); // Vec<u8>
        let data: Arc<[u8]> = raw.into(); // Arc<[u8]>

        let rgb_frame = RgbFrame {
            buffer: data.clone(),
            width: cfg.width,
            height: cfg.height,
            ssrc: Some(ssrc),
        };

        if let Err(e) = rgb_tx_vp8.send(rgb_frame) {
            eprintln!("[WARN] Error enviando a vp8: {:?}", e);
        }

        let rgb_frame = RgbFrame {
            buffer: data,
            width: cfg.width,
            height: cfg.height,
            ssrc: None,
        };

        if rgb_tx_ui.try_send(rgb_frame).is_err() {
            // Se dropea
        }
    }

    println!("[THREAD] thread camara finalizado");
    Ok(())
}

/*
if controller.is_running() {
    // Abrir la cámara si no está abierta
    if cam_ref.is_none() {
        cam_ref = Some(open_camera()?);
    }

    // Capturar frame real
    let frame = cam_ref.as_mut().unwrap().frame()?;
    send(frame);

} else {
    // Cerrar la cámara si estaba abierta → LED OFF
    cam_ref = None;

    // Enviar frame negro al encoder
    send(black_frame);
}
 */
