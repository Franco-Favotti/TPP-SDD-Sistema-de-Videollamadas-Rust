use image::{ImageBuffer, Rgb};
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};
use vpx_rs::YUVImageData;
use yuv::{
    BufferStoreMut, YuvChromaSubsampling, YuvPlanarImage, YuvPlanarImageMut, YuvRange,
    YuvStandardMatrix, rgb_to_yuv420, yuv420_to_rgb,
};

use nokhwa::{Camera, query};
use std::error::Error;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Condvar, Mutex};

pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 480;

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
    let stride = (w * 3) as u32; // RGB interleaved stride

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

    Ok(
        ImageBuffer::from_raw(visible_w as u32, visible_h as u32, rgb_data)
            .ok_or("No se pudo crear ImageBuffer")?,
    )
}

pub fn start_camera(
    controller: Arc<CameraController>,
    rgb_tx_vp8: SyncSender<RgbFrame>,
    rgb_tx_ui: SyncSender<RgbFrame>,
    ssrc: u32,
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

    // TODO: cambiar para que cuando la camara esta apagada se joine el thread.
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

        let raw = frame.as_raw().to_vec(); // Vec<u8>
        let data: Arc<[u8]> = raw.into(); // Arc<[u8]>

        let rgb_frame = RgbFrame {
            buffer: data.clone(),
            width: WIDTH,
            height: HEIGHT,
            ssrc: Some(ssrc),
        };

        if let Err(e) = rgb_tx_vp8.send(rgb_frame) {
            eprintln!("[WARN] Error enviando a vp8: {:?}", e);
        }

        let rgb_frame = RgbFrame {
            buffer: data,
            width: WIDTH,
            height: HEIGHT,
            ssrc: None,
        };

        // DEBUG
        // println!(
        //     "[CHANNEL] Enviando frame a la UI, tamaño del frame: {}",
        //     &rgb_frame.buffer.len()
        // );
        // println!(
        //     "[CHANNEL] Enviando frame a la UI, primeros 6 bytes: {:?}",
        //     &rgb_frame.buffer[0..6]
        // );

        if rgb_tx_ui.try_send(rgb_frame).is_err() {
            // Se dropea
        }
    }
}

pub type SharedFrame = Arc<(Mutex<Option<ImageBuffer<Rgb<u8>, Vec<u8>>>>, Condvar)>;

// #[cfg(test)]
// mod tests {
//     use super::*;
//     // use std::sync::{Arc, Condvar, Mutex};

//     ///Verifica que el controlador de camara se crea apagado
//     #[test]
//     fn test_camera_controller_creation() {
//         let controller = CameraController::new();
//         assert!(!controller.is_running());
//     }

//     ///Verifica el comportamiento por defecto del controlador
//     #[test]
//     fn test_camera_controller_default() {
//         let controller = CameraController::default();
//         assert!(!controller.is_running());
//     }

//     ///Verifica que la camara puede iniciarse y detenerse correctamente
//     #[test]
//     fn test_camera_controller_start_stop() {
//         let controller = CameraController::new();

//         controller.start_camera();
//         assert!(controller.is_running());

//         controller.stop_camera();
//         assert!(!controller.is_running());
//     }

//     ///Verifica que multiples llamadas a start_camera no generen error
//     #[test]
//     fn test_camera_controller_multiple_starts() {
//         let controller = CameraController::new();

//         controller.start_camera();
//         controller.start_camera(); // doble start

//         assert!(controller.is_running());
//     }

//     ///Verifica la conversion RGB->YUV con dimensiones pares validas
//     #[test]
//     fn test_rgb_to_yuv420p_dimensions() {
//         let width = 4u32;
//         let height = 4u32;
//         let rgb_data = vec![0u8; (width * height * 3) as usize];

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         let expected_size = (width * height + (width * height / 2)) as usize;
//         assert_eq!(yuv.len(), expected_size);
//     }

//     ///Verifica que la conversion falle con dimensiones impares
//     #[test]
//     fn test_rgb_to_yuv420p_odd_dimensions() {
//         let width = 3u32;
//         let height = 3u32;
//         let rgb_data = vec![0u8; (width * height * 3) as usize];

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         assert_eq!(yuv.len(), 0);
//     }

//     ///Verifica la conversion de un pixel negro (debe generar bajo valor Y)
//     #[test]
//     fn test_rgb_to_yuv420p_black_pixel() {
//         let width = 2u32;
//         let height = 2u32;
//         let rgb_data = vec![0u8; (width * height * 3) as usize];

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         assert!(!yuv.is_empty());
//         assert!(yuv[0] <= 20);
//     }

//     ///Verifica la conversion de un pixel blanco (alto valor Y)
//     #[test]
//     fn test_rgb_to_yuv420p_white_pixel() {
//         let width = 2u32;
//         let height = 2u32;
//         let rgb_data = vec![255u8; (width * height * 3) as usize];

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         assert!(!yuv.is_empty());
//         assert!(yuv[0] >= 230);
//     }

//     ///Verifica el tamaño correcto de los planos Y, U y V
//     #[test]
//     fn test_rgb_to_yuv420p_plane_sizes() {
//         let width = 4u32;
//         let height = 4u32;
//         let rgb_data = vec![128u8; (width * height * 3) as usize];

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         let y_size = (width * height) as usize;
//         let u_size = (width * height / 4) as usize;
//         let v_size = (width * height / 4) as usize;

//         assert_eq!(yuv.len(), y_size + u_size + v_size);
//     }

//     // ///Verifica la creacion de un frame compartido
//     // #[test]
//     // fn test_shared_frame_creation() {
//     //     let shared_frame: SharedFrame = Arc::new((Mutex::new(None), Condvar::new()));

//     //     let (lock, _cvar) = &*shared_frame;
//     //     let frame = lock.lock().unwrap();
//     //     assert!(frame.is_none());
//     // }

//     // ///Verifica la actualizacion del frame compartido
//     // #[test]
//     // fn test_shared_frame_update() {
//     //     let shared_frame: SharedFrame = Arc::new((Mutex::new(None), Condvar::new()));

//     //     let test_frame = ImageBuffer::from_fn(WIDTH, HEIGHT, |_x, _y| Rgb([255, 0, 0]));

//     //     let (lock, cvar) = &*shared_frame;
//     //     {
//     //         let mut frame = lock.lock().unwrap();
//     //         *frame = Some(test_frame);
//     //     }
//     //     cvar.notify_all();

//     //     let frame = lock.lock().unwrap();
//     //     assert!(frame.is_some());
//     // }

//     ///Verifica la creacion de un ImageBuffer con las dimensiones correctas
//     #[test]
//     fn test_image_buffer_creation() {
//         let img = ImageBuffer::from_fn(WIDTH, HEIGHT, |_x, _y| Rgb([0, 0, 0]));

//         assert_eq!(img.width(), WIDTH);
//         assert_eq!(img.height(), HEIGHT);
//         assert_eq!(img.len(), (WIDTH * HEIGHT * 3) as usize);
//     }

//     ///Verifica que la estructura Resolution funciona correctamente
//     #[test]
//     fn test_resolution_struct() {
//         let resolution = Resolution::new(WIDTH, HEIGHT);
//         assert_eq!(resolution.width(), WIDTH);
//         assert_eq!(resolution.height(), HEIGHT);
//     }

//     ///Verifica que los formatos de frame disponibles sean los esperados
//     #[test]
//     fn test_camera_format_frame_formats() {
//         let formats = [FrameFormat::MJPEG, FrameFormat::YUYV];
//         assert_eq!(formats.len(), 2);
//     }

//     ///Verifica que dos conversiones consecutivas generen el mismo resultado
//     #[test]
//     fn test_yuv_conversion_consistency() {
//         let width = 4u32;
//         let height = 4u32;
//         let rgb_data = vec![128u8; (width * height * 3) as usize];

//         let yuv1 = rgb_to_yuv420p(&rgb_data, width, height);
//         let yuv2 = rgb_to_yuv420p(&rgb_data, width, height);

//         assert_eq!(yuv1, yuv2);
//     }

//     ///Verifica que los valores RGB sean clampeados correctamente
//     #[test]
//     fn test_rgb_values_clamping() {
//         let width = 2u32;
//         let height = 2u32;

//         let mut rgb_data = Vec::new();
//         for _ in 0..(width * height) {
//             rgb_data.extend_from_slice(&[0, 128, 255]);
//         }

//         let yuv = rgb_to_yuv420p(&rgb_data, width, height);
//         assert!(!yuv.is_empty());
//     }

//     ///Verifica que el tipo de indice de camara sea correcto
//     #[test]
//     fn test_camera_index_type() {
//         let index = CameraIndex::Index(0);
//         match index {
//             CameraIndex::Index(i) => assert_eq!(i, 0),
//             _ => panic!("Expected Index variant"),
//         }
//     }

//     ///Verifica las banderas del encoder
//     #[test]
//     fn test_encoder_frame_flags() {
//         let flags = EncoderFrameFlags::empty();
//         assert!(flags.is_empty());

//         let force_kf = EncoderFrameFlags::FORCE_KF;
//         assert!(!force_kf.is_empty());
//     }

//     ///Verifica que el tipo de deadline del encoder sea el correcto
//     #[test]
//     fn test_encoding_deadline_types() {
//         let deadline = EncodingDeadline::Realtime;
//         assert!(matches!(deadline, EncodingDeadline::Realtime));
//     }

//     ///Verifica acceso a pixeles en ImageBuffer RGB
//     #[test]
//     fn test_rgb_image_buffer_pixel_access() {
//         let img = ImageBuffer::from_fn(WIDTH, HEIGHT, |x, _| {
//             if x < WIDTH / 2 {
//                 Rgb([255, 0, 0])
//             } else {
//                 Rgb([0, 0, 255])
//             }
//         });

//         let pixel_left = img.get_pixel(0, 0);
//         let pixel_right = img.get_pixel(WIDTH - 1, 0);

//         assert_eq!(*pixel_left, Rgb([255, 0, 0]));
//         assert_eq!(*pixel_right, Rgb([0, 0, 255]));
//     }

//     ///Verifica que las constantes globales tengan los valores esperados
//     #[test]
//     fn test_constants_values() {
//         assert_eq!(WIDTH, 640);
//         assert_eq!(HEIGHT, 480);
//     }
// }
