# Cámara (Módulo de Captura de Video)

## ¿Qué es el módulo de cámara?

El módulo **Camera** permite capturar y mostrar video en tiempo real desde una cámara conectada al sistema (como una webcam).  
Se integra con el cliente P2P para ofrecer la posibilidad de activar o desactivar la cámara desde la consola mediante los comandos:

```
/cam on  
/cam off
```

---

## ¿Cómo funciona?

El módulo está diseñado para ser **simple, controlado y no bloqueante**, usando un hilo dedicado para la cámara y un controlador de estado (`CameraController`).

### 1. Controlador (`CameraController`)

El controlador mantiene un estado compartido (`running`) protegido por un `Mutex`, que indica si la cámara debe mostrar video o un frame negro.

```rust
pub struct CameraController {
    pub running: Arc<Mutex<bool>>,
}
```

Este estado puede modificarse con los métodos:
- `start_camera()` → enciende la cámara.
- `stop_camera()` → apaga la cámara.
  
---

### 2. Captura de Video

Para capturar video se utiliza la librería **[nokhwa](https://crates.io/crates/nokhwa)**, que ofrece una API sencilla sobre **V4L2** (Linux).  
El flujo general es:

1. Detectar automáticamente la primera cámara disponible en `/dev/video*`.  
   Si una está ocupada, se intenta con la siguiente.  
2. Inicializar la cámara con un formato solicitado **(MJPEG, 640x480, 30 fps)**.  
3. Crear una ventana con **minifb**.  
4. Mientras la ventana esté abierta:
   - Si `running = true`, mostrar el frame actual.  
   - Si `running = false`, mostrar una pantalla negra.

Esto permite pausar la cámara sin cerrarla ni liberar el dispositivo.

---

### 3. Ventana

La visualización se maneja con **minifb**, una librería liviana para mostrar buffers de píxeles.  
El frame de cada iteración se traduce a un `Vec<u32>` para ser renderizado.

Cuando la cámara está apagada (`/cam off`), la ventana permanece abierta, pero muestra un buffer negro.

---

## Dependencias Principales

| Librería | Uso | Descripción |
|-----------|-----|-------------|
| **nokhwa** | Captura | API de cámaras multiplataforma (V4L2). |
| **minifb** | Render | Crea una ventana para mostrar los frames capturados. |
| **image** | Procesamiento | Decodificación de los frames RGB. |
| **std::sync (Arc, Mutex)** | Concurrencia | Control del estado compartido de la cámara. |

---

## Ejemplo de Flujo

### Terminal (consola interactiva)

```
> /cam on
[CAMERA] encendida

> /cam off
[CAMERA] apagada
```

Mientras tanto, la ventana mostrará el video o quedará completamente negra según el estado.

---

## Rol dentro del Proyecto

El módulo de cámara complementa la experiencia P2P permitiendo:
- Ver video local de prueba.
- Integrar futuras funciones de transmisión RTP o codificación.  
- Mantener un control sencillo y directo desde la línea de comandos.

---

## Diseño y Decisiones

- Se priorizó **simplicidad sobre complejidad**, evitando dependencias pesadas como OpenCV.  
- Se implementó **detección automática** de cámaras disponibles (`/dev/video*`) para facilitar el uso con múltiples peers.

---

## Estructura del Módulo Camera

### `camera.rs`
Define las funciones y estructuras principales:

- `CameraController` → Control de estado.  
- `start_camera()` → Inicia el loop de video.  
- `stop_camera()` → Apaga el stream (pantalla negra).  
- Detección automática de cámaras disponibles en `/dev/video*`.

### `threads.rs`
Lanza el hilo de ejecución de la cámara con:
```rust
pub fn start_camera_thread() -> Arc<CameraController>;
```

### `commands.rs`
Agrega soporte a los comandos:
```
/cam on  → enciende la cámara  
/cam off → apaga la cámara
```

---

## Resumen

| Componente | Rol |
|-------------|-----|
| **CameraController** | Mantiene el estado de ejecución. |
| **start_camera()** | Inicia la captura de video. |
| **stop_camera()** | Apaga la cámara (pantalla negra). |
| **threads.rs** | Ejecuta el hilo de la cámara. |
| **commands.rs** | Gestiona los comandos de consola `/cam`. |
| **Detección automática** | Busca la primera cámara libre disponible en `/dev/video*`. |

---
