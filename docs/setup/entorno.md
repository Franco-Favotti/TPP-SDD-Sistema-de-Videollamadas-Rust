# Entorno de desarrollo de RoomRTC

## Requisitos
- R1: paquetes del sistema: build-essential pkg-config cmake libvpx-dev libasound2-dev
  libssl-dev libudev-dev libopus-dev valgrind iproute2 jq  (requiere sudo: lo instala una persona)
- R2: Rust 1.97.0 con clippy, rustfmt y llvm-tools-preview
  (la versión la fija rust-toolchain.toml en la raíz del repo; rustup la usa automáticamente)
- R3: cargo-llvm-cov, cargo-valgrind y cargo-sonar-scanner
- R4: Node.js 20.19 o superior (instalado con nvm)
- R5: OpenSpec (@fission-ai/openspec)

## Verificación (todas deben mostrar versión o pasar)
- dpkg-query -W -f='${db:Status-Abbrev} ${Package} ${Version}\n' build-essential pkg-config
  cmake libvpx-dev libasound2-dev libssl-dev libudev-dev libopus-dev valgrind iproute2 jq
  (cada línea debe empezar con ii)
- cargo --version ; rustup component list --installed --toolchain 1.97.0
- cargo llvm-cov --version ; cargo install --list | grep cargo-valgrind ; cargo sonar-scanner --version
- node --version (>= 20.19) ; command -v node (ruta bajo ~/.nvm/versions/node/) ; openspec --version
- cargo build en el repo termina sin errores