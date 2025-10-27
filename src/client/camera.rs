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

fn rgb_to_yuv420p(rgb: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;

    let mut y = vec![0u8; w * h];
    let mut u = vec![0u8; w * h / 4];
    let mut v = vec![0u8; w * h / 4];

    for j in 0..h {
        for i in 0..w {
            let idx = (j * w + i) * 3;
            let r = rgb[idx] as f32;
            let g = rgb[idx + 1] as f32;
            let b = rgb[idx + 2] as f32;

            let yy = (0.257 * r + 0.504 * g + 0.098 * b + 16.0).clamp(0.0, 255.0) as u8;
            let uu = (-0.148 * r - 0.291 * g + 0.439 * b + 128.0).clamp(0.0, 255.0) as u8;
            let vv = (0.439 * r - 0.368 * g - 0.071 * b + 128.0).clamp(0.0, 255.0) as u8;

            y[j * w + i] = yy;

            if j % 2 == 0 && i % 2 == 0 {
                let uv_idx = (j / 2) * (w / 2) + (i / 2);
                u[uv_idx] = uu;
                v[uv_idx] = vv;
            }
        }
    }

    let mut out = Vec::with_capacity(y.len() + u.len() + v.len());
    out.extend_from_slice(&y);
    out.extend_from_slice(&u);
    out.extend_from_slice(&v);
    out
}

/// Encode: RGB → VP8 bytes
pub fn encode_frame(
    encoder: &mut Encoder<u8>,
    frame: &ImageBuffer<Rgb<u8>, Vec<u8>>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let width = frame.width();
    let height = frame.height();

    // Paso 1: convertir RGB → YUV420p (planar)
    let yuv_bytes = rgb_to_yuv420p(frame.as_raw(), width, height);

    // Paso 2: preparar frame YUV
    let image = YUVImageData::<u8>::from_raw_data(
        ImageFormat::I420,
        width as usize,
        height as usize,
        &yuv_bytes,
    )?;

    // Paso 3: codificar
    let packets = encoder.encode(
        0,
        1,
        image,
        EncodingDeadline::GoodQuality,
        EncoderFrameFlags::empty(),
    )?;

    // Paso 4: juntar todos los bytes
    let mut encoded = Vec::new();
    let mut packet_count = 0;

    for packet in packets {
        if let Packet::CompressedFrame(f) = packet {
            
            encoded.extend_from_slice(&f.data);
            packet_count += 1;
        }
    }

    Ok(encoded)
}

pub fn decode_vp8(
    decoder: &mut vpx_rs::Decoder,
    encoded_data: &[u8],
) -> Result<ImageBuffer<Rgb<u8>, Vec<u8>>, Box<dyn std::error::Error>> {
    

    // Decodificar los frames (iterador)
    let mut frames = decoder.decode(encoded_data)?;
    let decoded_image = frames.next().ok_or("No se pudo decodificar ningún frame")?;

    // Obtener los planos de la imagen
    let yuv_data = match decoded_image.data() {
        vpx_rs::dec::DecodedImageData::Data8b(data) => data,
        _ => return Err("Formato de 16-bit no soportado".into()),
    };

    let planes = yuv_data.planes();
    let width = planes.y_stride(); // stride ≈ ancho visible
    let height = planes.y.len() / planes.y_stride();

    // Planos YUV
    let y_plane = planes.y;
    let y_stride = planes.y_stride();

    let (u_plane, u_stride, v_plane, v_stride) = match &planes.uv {
        vpx_rs::image::UVImagePlanes::Separate(uv_planes) => (
            uv_planes.u,
            uv_planes.u_stride(),
            uv_planes.v,
            uv_planes.v_stride(),
        ),
        _ => return Err("Formato UV entrelazado no soportado".into()),
    };

    // Convertir YUV420p → RGB (con protección de bordes)
    let mut rgb_data = vec![0u8; width * height * 3];

    for y in 0..height {
        let y_row_start = y * y_stride;
        let uv_row_index = y / 2;
        let u_row_start = uv_row_index * u_stride;
        let v_row_start = uv_row_index * v_stride;

        for x in 0..width {
            // Evitar lecturas fuera de los límites (por si width/height no son pares)
            if y_row_start + x >= y_plane.len() {
                continue;
            }

            let y_val = y_plane[y_row_start + x] as f32;

            let u_idx = u_row_start + (x / 2).min(u_stride - 1);
            let v_idx = v_row_start + (x / 2).min(v_stride - 1);

            let u_val = u_plane.get(u_idx).copied().unwrap_or(128) as f32 - 128.0;
            let v_val = v_plane.get(v_idx).copied().unwrap_or(128) as f32 - 128.0;

            let c = (y_val - 16.0).max(0.0);
            let r = (1.164 * c + 1.596 * v_val).clamp(0.0, 255.0) as u8;
            let g = (1.164 * c - 0.392 * u_val - 0.813 * v_val).clamp(0.0, 255.0) as u8;
            let b = (1.164 * c + 2.017 * u_val).clamp(0.0, 255.0) as u8;

            let idx = (y * width + x) * 3;
            rgb_data[idx] = r;
            rgb_data[idx + 1] = g;
            rgb_data[idx + 2] = b;
        }
    }


    // Crear imagen RGB
    Ok(ImageBuffer::from_raw(width as u32, height as u32, rgb_data)
        .ok_or("No se pudo crear ImageBuffer")?)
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
                CameraIndex::Index(0) => true,
                _ => false,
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
            ImageBuffer::from_fn(WIDTH, HEIGHT, |_x, _y| Rgb([0, 0, 0]))
        };

        {
            let mut frame_lock = lock.lock().unwrap();
            *frame_lock = Some(frame);
        }

        // Notifica a los threads que se envio un frame
        condvar.notify_all();
    }
}

pub type SharedFrame = Arc<(Mutex<Option<ImageBuffer<Rgb<u8>, Vec<u8>>>>, Condvar)>;
