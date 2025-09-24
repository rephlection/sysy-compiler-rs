FROM maxxing/compiler-dev
RUN rustup toolchain uninstall stable && rustup toolchain install stable
