use minifb::{Window, WindowOptions};
use nokhwa::utils::{
    ApiBackend, CameraFormat, FrameFormat, RequestedFormat, RequestedFormatType, Resolution,
};
use nokhwa::{Camera, query};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Inicia la cámara y muestra la ventana.
/// Si "running" es "false", muestra un frame negro.
pub fn start_camera(controller: Arc<CameraController>) -> Result<(), Box<dyn std::error::Error>> {
    let resolution = Resolution::new(640, 480);
    let camera_format = CameraFormat::new(resolution, FrameFormat::MJPEG, 30);
    let requested = RequestedFormat::new::<nokhwa::pixel_format::RgbFormat>(
        RequestedFormatType::Closest(camera_format),
    );

    // Buscar automáticamente la primera cámara disponible
    let cameras = query(ApiBackend::Video4Linux)?;
    if cameras.is_empty() {
        return Err("No se detectaron cámaras disponibles".into());
    }

    let mut cam = None;
    for info in cameras.into_iter() {
        let index = info.index();
        println!("Intentando abrir cámara con índice {:?}", index);
        match Camera::new(index.clone(), requested) {
            Ok(mut c) => {
                if c.open_stream().is_ok() {
                    println!("Cámara abierta con índice {:?}", index);
                    cam = Some(c);
                    break;
                } else {
                    println!("Cámara {:?} ocupada, intentando siguiente...", index);
                }
            }
            Err(_) => {
                println!("Error intentando abrir cámara con índice {:?}", index);
                continue;
            }
        }
    }

    // Crear Ventana
    let mut window = Window::new(
        "Bogosoft - Cámara ( '/cam off' para apagar, '/cam on' para encender)",
        resolution.width() as usize,
        resolution.height() as usize,
        WindowOptions::default(),
    )?;
    window.limit_update_rate(Some(Duration::from_millis(33)));

    while window.is_open() {
        if !controller.is_running() {
            // Mostrar pantalla negra cuando está apagada
            let black_frame = vec![0u32; (resolution.width() * resolution.height()) as usize];
            window.update_with_buffer(
                &black_frame,
                resolution.width() as usize,
                resolution.height() as usize,
            )?;
            continue;
        }

        // Mostrar imagen real
        let cam_ref = match cam.as_mut() {
            Some(c) => c,
            None => {
                eprintln!("No hay cámara disponible, terminando captura.");
                return Ok(());
            }
        };

        let frame = cam_ref.frame()?;

        let decoded = frame.decode_image::<nokhwa::pixel_format::RgbFormat>()?;
        let buffer: Vec<u32> = decoded
            .chunks(3)
            .map(|rgb| {
                let r = rgb[0] as u32;
                let g = rgb[1] as u32;
                let b = rgb[2] as u32;
                (r << 16) | (g << 8) | b
            })
            .collect();

        window.update_with_buffer(
            &buffer,
            resolution.width() as usize,
            resolution.height() as usize,
        )?;
    }

    Ok(())
}
