# Compiles the Linux and Windows libraries from the sources mounted at /source.
FROM ubuntu:20.04

RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    ca-certificates curl gcc gcc-aarch64-linux-gnu gcc-mingw-w64-x86-64 gcc-x86-64-linux-gnu \
    libc6-dev libc6-dev-amd64-cross libc6-dev-arm64-cross >/dev/null \
  && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --quiet --profile minimal --default-toolchain none

ENV PATH=/root/.cargo/bin:$PATH \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc

COPY build.sh smoke.c /
CMD ["/build.sh"]
