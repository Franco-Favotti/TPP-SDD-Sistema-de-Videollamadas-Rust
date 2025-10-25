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

    println!("[DEBUG ENCODE] Codificando frame {}x{}", width, height);

    // Paso 1: convertir RGB → YUV420p (planar)
    let yuv_bytes = rgb2yuv420::convert_rgb_to_yuv420p(frame.as_raw(), width, height, 3);
    println!("[DEBUG ENCODE] YUV bytes generados: {}", yuv_bytes.len());

    // Paso 2: preparar el frame
    let image = YUVImageData::<u8>::from_raw_data(
        ImageFormat::I420,
        width as usize,
        height as usize,
        &yuv_bytes,
    )?;

    // Paso 3: codificar
    let packets = encoder.encode(
        0, // frame_counter
        1, // duration
        image,
        EncodingDeadline::GoodQuality,
        EncoderFrameFlags::empty(),
    )?;

    // Paso 4: juntar todos los bytes de salida
    let mut encoded = Vec::new();
    let mut packet_count = 0;

    for packet in packets {
        if let Packet::CompressedFrame(f) = packet {
            println!(
                "[DEBUG ENCODE] Packet {}: {} bytes",
                packet_count,
                f.data.len()
            );
            encoded.extend_from_slice(&f.data);
            packet_count += 1;
        }
    }

    println!(
        "[DEBUG ENCODE] {} paquetes VP8, {} bytes totales",
        packet_count,
        encoded.len()
    );

    // Verificar header VP8
    if encoded.len() >= 16 {
        println!("[DEBUG ENCODE] Header VP8: {:02X?}", &encoded[..16]);
    }

    Ok(encoded)
}

pub fn decode_vp8(
    decoder: &mut vpx_rs::Decoder,
    encoded_data: &[u8],
) -> Result<ImageBuffer<Rgb<u8>, Vec<u8>>, Box<dyn std::error::Error>> {
    // Decodificar el frame VP8
    let mut frames = decoder.decode(encoded_data)?;

    // Obtener el primer frame decodificado usando next()
    let decoded_image = frames.next().ok_or("No se pudo decodificar ningún frame")?;

    // Extraer dimensiones
    let width = decoded_image.width();
    let height = decoded_image.height();

    // Obtener los datos YUV según el tipo (8-bit o 16-bit)
    let yuv_data = match decoded_image.data() {
        vpx_rs::dec::DecodedImageData::Data8b(data) => data,
        vpx_rs::dec::DecodedImageData::Data16b(_) => {
            return Err("Formato de 16-bit no soportado".into());
        }
    };

    // Obtener los planos YUV
    let planes = yuv_data.planes();
    let y_plane = planes.y;
    let y_stride = planes.y_stride();

    // Extraer los planos U y V según si están separados o entrelazados
    let (u_plane, u_stride, v_plane, _v_stride) = match &planes.uv {
        vpx_rs::image::UVImagePlanes::Separate(uv_planes) => (
            uv_planes.u,
            uv_planes.u_stride(),
            uv_planes.v,
            uv_planes.v_stride(),
        ),
        vpx_rs::image::UVImagePlanes::Interleaved(_) => {
            return Err("Formato entrelazado UV no soportado actualmente".into());
        }
    };

    // Crear buffer RGB
    let mut rgb_data = Vec::with_capacity((width * height * 3) as usize);

    // Convertir YUV420 a RGB
    for y in 0..height {
        for x in 0..width {
            let y_idx = (y * y_stride as u32 + x) as usize;
            let uv_idx = ((y / 2) * u_stride as u32 + (x / 2)) as usize;

            let y_val = y_plane[y_idx] as i32;
            let u_val = u_plane[uv_idx] as i32 - 128;
            let v_val = v_plane[uv_idx] as i32 - 128;

            // Conversión YUV a RGB
            let r = (y_val + (1.402 * v_val as f32) as i32).clamp(0, 255) as u8;
            let g = (y_val - (0.344 * u_val as f32) as i32 - (0.714 * v_val as f32) as i32)
                .clamp(0, 255) as u8;
            let b = (y_val + (1.772 * u_val as f32) as i32).clamp(0, 255) as u8;

            rgb_data.push(r);
            rgb_data.push(g);
            rgb_data.push(b);
        }
    }

    // Crear ImageBuffer desde los datos RGB
    ImageBuffer::from_raw(width, height, rgb_data)
        .ok_or_else(|| "No se pudo crear ImageBuffer desde datos RGB".into())
}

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
