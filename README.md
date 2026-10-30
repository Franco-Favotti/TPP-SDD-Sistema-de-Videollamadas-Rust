# Taller de Programacion BogoSoft

## Integrantes

- Ariel Salmaso :: 111139
- Camilo Ignacio Campos Durán :: 109368
- Franco Favotti :: 109388
- Lorenzo Greco :: 110118

## Como usar

A continuacion se detallan los pasos para compilar y ejecutar el programa.

### Compilacion

```Bash
cargo build
```

### Como correr

En terminales diferentes, ejecutar las siguientes lineas, de acuerdo a cual terminal quiere que corresponda:

> 1) Iniciar el servidor

```Bash
cargo run --bin servidor
```

> 2) Iniciar **un** cliente

```Bash
cargo run --bin cliente
```

[Nota:] Para poder visualizar mejor la aplicación en completo, será necesario iniciar 2 clientes como mínimo

> 3) Flujo

Ya iniciada la *app* tendremos apartados como "Registrar" o "Iniciar Sesión", selecionamos lo correspondiente y ya una vez *"logeados"* podremos realizar llamdaas entre los **usuarios registrados**

## Indicador de calidad de la llamada

Durante una videollamada, la fila del título muestra un indicador con el estado de la conexión con el otro participante. Sale de los reportes RTCP (SR y RR) que los clientes ya intercambian cada segundo, sin tráfico nuevo.

| Estado | Color | Condición |
| --- | --- | --- |
| **Buena** | Verde | Pérdida menor a 2 %, jitter menor a 30 ms y RTT menor a 150 ms |
| **Regular** | Amarillo | Alguna métrica supera el umbral de "Buena", pero ninguna llega al de "Mala" |
| **Mala** | Rojo | Pérdida de 10 % o más, jitter de 100 ms o más, o RTT de 400 ms o más |
| **Sin datos** | Gris | Comienzo de la llamada, o 5 segundos sin reportes |

- El estado es el **peor** entre lo que recibimos y lo que enviamos (según el reporte del otro participante), para video y para audio.
- Bajar de nivel es inmediato; subir exige 3 reportes seguidos en el nivel mejor, para que el indicador no parpadee.
- Al hacer clic en el indicador se abre la ventana "Calidad de la llamada", abajo a la izquierda, con una fila por sentido y medio (Envío video, Envío audio, Recepción video, Recepción audio): su estado, la pérdida en %, el jitter en ms y el RTT en ms ("RTT —" cuando todavía no hay dato). Otro clic la cierra.

Los umbrales se leen de `config/client.config`. Son enteros; si falta una clave se usa su valor por defecto, y si alguna es inválida (no numérica, negativa, "Buena" mayor que "Mala", histéresis o tiempo sin datos en 0) el cliente lo registra en el log y usa todos los valores por defecto.

| Clave | Por defecto | Significado |
| --- | --- | --- |
| `quality_loss_good_pct` | 2 | Pérdida (%) por debajo de la cual es "Buena" |
| `quality_loss_bad_pct` | 10 | Pérdida (%) desde la cual es "Mala" |
| `quality_jitter_good_ms` | 30 | Jitter (ms) por debajo del cual es "Buena" |
| `quality_jitter_bad_ms` | 100 | Jitter (ms) desde el cual es "Mala" |
| `quality_rtt_good_ms` | 150 | RTT (ms) por debajo del cual es "Buena" |
| `quality_rtt_bad_ms` | 400 | RTT (ms) desde el cual es "Mala" |
| `quality_hysteresis_reports` | 3 | Reportes seguidos para subir de nivel |
| `quality_stale_secs` | 5 | Segundos sin reportes hasta "Sin datos" |

Cómo probarlo:

```Bash
# Tests del indicador (sin red, cámara ni tiempo real)
cargo test calidad_

# Con dos clientes en la misma máquina, degradar la red de loopback (requiere sudo y tc)
./test_network.sh 4g-bad    # 8 % de pérdida, 120 ms de delay
./test_network.sh extreme   # 20 % de pérdida, 200 ms de delay
./test_network.sh clean     # vuelve a la red normal
```

Los detalles (de dónde sale cada métrica, limitaciones de la medición) están en [`docs/calidad_llamada.md`](docs/calidad_llamada.md).

## Como testear

Ejecute el siguiente comando para ejecutar todos los test correspondientes:

```Bash
cargo test
```
