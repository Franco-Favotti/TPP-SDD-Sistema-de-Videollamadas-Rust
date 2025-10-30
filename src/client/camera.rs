use image::{ImageBuffer, Rgb};
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};
use vpx_rs::{Encoder, EncoderFrameFlags, EncodingDeadline, ImageFormat, Packet, YUVImageData, YUVImageDataOwned};

use nokhwa::{Camera, query};
use std::error::Error;
use std::sync::{Arc, Condvar, Mutex};

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;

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

pub fn rgb_to_yuv420p(rgb_data: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;

    if w % 2 != 0 || h % 2 != 0 {
        eprintln!("Advertencia: Las dimensiones deben ser pares para YUV 4:2:0.");
        return Vec::new();
    }

    let y_size = w * h;
    let uv_w = w / 2;
    let uv_h = h / 2;
    let uv_size = uv_w * uv_h;

    let mut yuv_buffer = vec![0u8; y_size + uv_size * 2];
    let (y_plane, uv_planes) = yuv_buffer.split_at_mut(y_size);
    let (u_plane, v_plane) = uv_planes.split_at_mut(uv_size);

    for j in 0..h {
        for i in 0..w {
            let rgb_idx = (j * w + i) * 3;
            let r = rgb_data[rgb_idx] as i32;
            let g = rgb_data[rgb_idx + 1] as i32;
            let b = rgb_data[rgb_idx + 2] as i32;

            let y_val = ((299 * r + 587 * g + 114 * b + 500) / 1000).clamp(0, 255) as u8;
            y_plane[j * w + i] = y_val;
        }
    }

    for j in 0..uv_h {
        for i in 0..uv_w {
            let x0 = i * 2;
            let y0 = j * 2;

            let mut r_sum: i32 = 0;
            let mut g_sum: i32 = 0;
            let mut b_sum: i32 = 0;

            for dy in 0..2 {
                for dx in 0..2 {
                    let xx = x0 + dx;
                    let yy = y0 + dy;
                    let idx = (yy * w + xx) * 3;
                    r_sum += rgb_data[idx] as i32;
                    g_sum += rgb_data[idx + 1] as i32;
                    b_sum += rgb_data[idx + 2] as i32;
                }
            }

            let r_avg = r_sum / 4;
            let g_avg = g_sum / 4;
            let b_avg = b_sum / 4;

            let u_val = ((-169 * r_avg - 331 * g_avg + 500 * b_avg + 128000) / 1000).clamp(0, 255) as u8;
            let v_val = ((500 * r_avg - 419 * g_avg - 81 * b_avg + 128000) / 1000).clamp(0, 255) as u8;

            let uv_idx = j * uv_w + i;
            u_plane[uv_idx] = u_val;
            v_plane[uv_idx] = v_val;
        }
    }

    yuv_buffer
}

pub fn encode_frame_vpx(
    encoder: &mut Encoder<u8>, 
    frame_rgb: &ImageBuffer<Rgb<u8>, Vec<u8>>,
    pts: i64, 
    duration: u64, 
    deadline: EncodingDeadline,
    flags: EncoderFrameFlags,
) -> Result<Vec<u8>, Box<dyn Error>> {
    
    let width = frame_rgb.width();
    let height = frame_rgb.height();
    let width_usize = width as usize;
    let height_usize = height as usize;

    let yuv_bytes = rgb_to_yuv420p(frame_rgb.as_raw(), width, height);
    if yuv_bytes.is_empty() {
         return Err("Fallo en la conversión a YUV 4:2:0. Dimensiones inválidas.".into());
    }

    let vpx_image_owned = YUVImageDataOwned::from_raw_data_vec(
        ImageFormat::I420,
        width_usize,
        height_usize,
        yuv_bytes,
    ).map_err(|e| format!("Fallo al crear YUVImageDataOwned: {:?}", e))?;
    
    let image_data_ref = YUVImageData::from_raw_data(
        ImageFormat::I420, 
        width_usize, 
        height_usize, 
        vpx_image_owned.as_raw_data()
    )?;

    let mut encoded_data = Vec::new();

    let packet_iter = encoder.encode(
        pts,          
        duration,     
        image_data_ref.clone(), 
        deadline,     
        flags,        
    )?;
    
    for packet in packet_iter {
        if let Packet::CompressedFrame(frame) = packet {
            encoded_data.extend_from_slice(&frame.data);
        }
    }

    Ok(encoded_data)
}

pub fn decode_vp8(
    decoder: &mut vpx_rs::Decoder,
    encoded_data: &[u8],
) -> Result<ImageBuffer<Rgb<u8>, Vec<u8>>, Box<dyn Error>> {
    let mut frames = decoder.decode(encoded_data)?;
    let decoded_image = frames.next().ok_or("No se pudo decodificar ningún frame")?;

    let visible_w = decoded_image.width() as usize;
    let visible_h = decoded_image.height() as usize;

    let yuv_data = match decoded_image.data() {
        vpx_rs::dec::DecodedImageData::Data8b(data) => data,
        _ => return Err("Formato de 16-bit no soportado".into()),
    };

    let planes = yuv_data.planes();

    let y_plane = planes.y;
    let y_stride = planes.y_stride() as usize;

    let (u_plane, u_stride, v_plane, v_stride) = match &planes.uv {
        vpx_rs::image::UVImagePlanes::Separate(uv_planes) => (
            uv_planes.u,
            uv_planes.u_stride() as usize,
            uv_planes.v,
            uv_planes.v_stride() as usize,
        ),
        _ => return Err("Formato UV entrelazado no soportado".into()),
    };

    let mut rgb_data = vec![0u8; visible_w * visible_h * 3];

    for y in 0..visible_h {
        let y_row_start = y * y_stride;
        let uv_row = y / 2;
        let u_row_start = uv_row * u_stride;
        let v_row_start = uv_row * v_stride;

        for x in 0..visible_w {
            let y_val = y_plane[y_row_start + x] as f32;
            let u_idx = u_row_start + (x / 2).min(u_stride - 1);
            let v_idx = v_row_start + (x / 2).min(v_stride - 1);
            let u_val = u_plane[u_idx] as f32 - 128.0;
            let v_val = v_plane[v_idx] as f32 - 128.0;

            let c = (y_val - 16.0).max(0.0);
            let r = (1.164 * c + 1.596 * v_val).clamp(0.0, 255.0) as u8;
            let g = (1.164 * c - 0.392 * u_val - 0.813 * v_val).clamp(0.0, 255.0) as u8;
            let b = (1.164 * c + 2.017 * u_val).clamp(0.0, 255.0) as u8;

            let idx = (y * visible_w + x) * 3;
            rgb_data[idx] = r;
            rgb_data[idx + 1] = g;
            rgb_data[idx + 2] = b;
        }
    }

    Ok(ImageBuffer::from_raw(visible_w as u32, visible_h as u32, rgb_data)
        .ok_or("No se pudo crear ImageBuffer")?)
}



pub fn start_camera(
    controller: Arc<CameraController>,
    shared_frame: SharedFrame,
) -> Result<(), Box<dyn Error>> {
    let resolution = Resolution::new(WIDTH, HEIGHT);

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

        condvar.notify_all();
    }
}

pub type SharedFrame = Arc<(Mutex<Option<ImageBuffer<Rgb<u8>, Vec<u8>>>>, Condvar)>;
