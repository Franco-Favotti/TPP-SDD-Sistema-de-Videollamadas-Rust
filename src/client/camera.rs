use image::{ImageBuffer, Rgb};
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};
use vpx_rs::{Encoder, EncoderFrameFlags, EncodingDeadline, ImageFormat, Packet, YUVImageData};

use nokhwa::{Camera, query};
use std::error::Error;
use std::sync::{Arc, Condvar, Mutex};

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;

/// Estructura compartida para el control del estado de la cámara.
pub struct CameraController {
    pub running: Arc<Mutex<bool>>,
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

/// Intenta abrir la cámara con varios formatos y retorna la cámara abierta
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

    // Fallback a cualquier formato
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

pub fn encode_frame(
    encoder: &mut Encoder<u8>,
    frame: &ImageBuffer<Rgb<u8>, Vec<u8>>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let width = frame.width();
    let height = frame.height();

    // Paso 1: convertir RGB → YUV420p (planar)
    let yuv_bytes = rgb2yuv420::convert_rgb_to_yuv420p(frame.as_raw(), width, height, 3);

    // Paso 3: preparar el frame
    let image = YUVImageData::<u8>::from_raw_data(
        ImageFormat::I420,
        width as usize,
        height as usize,
        &yuv_bytes,
    )?;

    // Paso 4: codificar
    let packets = encoder.encode(
        0, // frame_counter
        1, // duration
        image,
        EncodingDeadline::GoodQuality, // balance entre latencia y calidad
        EncoderFrameFlags::empty(),
    )?;

    // Paso 5: juntar todos los bytes de salida
    let mut encoded = Vec::new();
    for packet in packets {
        if let Packet::CompressedFrame(f) = packet {
            encoded.extend_from_slice(&f.data);
        }
    }

    Ok(encoded)
}

pub fn decoded_vp8() {}

pub fn start_camera(
    controller: Arc<CameraController>,
    shared_frame: SharedFrame,
) -> Result<(), Box<dyn Error>> {
    let resolution = Resolution::new(WIDTH, HEIGHT);

    // Listar cámaras físicas
    let cameras = match query(ApiBackend::Video4Linux) {
        Ok(cam_list) => cam_list
            .into_iter()
            .filter(|info| match info.index() {
                CameraIndex::Index(0) => true, // si quieres usar la cámara 0
                _ => false,                    // ignorar otras cámaras
            })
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

    // Intentar abrir la primera cámara disponible
    for info in cameras.into_iter() {
        let index = info.index();
        println!("Intentando abrir cámara con índice {:?}", index);

        if let Some(cam) = try_camera(index.clone(), resolution) {
            cam_ref = Some(cam);
            break;
        }
    }

    if cam_ref.is_none() {
        return Err("[Camera Error] No se pudo abrir ninguna cámara".into());
    }

    let (lock, condvar) = &*shared_frame;
    loop {
        let cam_ref = cam_ref.as_mut().unwrap();

        let frame = if controller.is_running() {
            match cam_ref.frame() {
                Ok(f) => f.decode_image::<nokhwa::pixel_format::RgbFormat>().unwrap(),
                Err(_) => continue,
            }
        } else {
            ImageBuffer::from_fn(640, 480, |_x, _y| Rgb([0, 0, 0]))
        };

        {
            let mut frame_lock = lock.lock().unwrap();
            *frame_lock = Some(frame);
        }

        // Notifica a los threads que se envio un frame
        condvar.notify_all();
    }

    // Crear ventana
    // let mut window = Window::new(
    //     "Bogosoft - Cámara",
    //     resolution.width() as usize,
    //     resolution.height() as usize,
    //     WindowOptions::default(),
    // )?;

    // window.limit_update_rate(Some(Duration::from_millis(33)));

    // while window.is_open() {
    //     if !controller.is_running() {
    //         let black_frame = vec![0u32; (resolution.width() * resolution.height()) as usize];
    //         if let Err(e) = window.update_with_buffer(
    //             &black_frame,
    //             resolution.width() as usize,
    //             resolution.height() as usize,
    //         ) {
    //             eprintln!("[ERROR] Error mostrando frame negro: {:?}", e);
    //         }
    //         continue;
    //     }

    //     let cam_ref = cam_ref.as_mut().unwrap();

    //     let frame = match cam_ref.frame() {
    //         Ok(f) => f,
    //         Err(e) => {
    //             eprintln!("[ERROR] Error capturando frame: {:?}", e);
    //             continue;
    //         }
    //     };

    //     let decoded = match frame.decode_image::<nokhwa::pixel_format::RgbFormat>() {
    //         Ok(d) => d,
    //         Err(e) => {
    //             eprintln!("[ERROR] Error decodificando frame: {:?}", e);
    //             continue;
    //         }
    //     };

    //     let buffer: Vec<u32> = decoded
    //         .chunks(3)
    //         .map(|rgb| {
    //             let r = rgb[0] as u32;
    //             let g = rgb[1] as u32;
    //             let b = rgb[2] as u32;
    //             (r << 16) | (g << 8) | b
    //         })
    //         .collect();

    //     if let Err(e) = window.update_with_buffer(
    //         &buffer,
    //         resolution.width() as usize,
    //         resolution.height() as usize,
    //     ) {
    //         eprintln!("[ERROR] Error actualizando ventana: {:?}", e);
    //     }
    // }
}

pub type SharedFrame = Arc<(Mutex<Option<ImageBuffer<Rgb<u8>, Vec<u8>>>>, Condvar)>;
