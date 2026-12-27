# Compiles the Linux and Windows libraries from the sources mounted at /source.
FROM ubuntu:20.04

RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends \
    ca-certificates curl gcc gcc-aarch64-linux-gnu gcc-mingw-w64-x86-64 gcc-x86-64-linux-gnu \
    libc6-dev libc6-dev-amd64-cross libc6-dev-arm64-cross >/dev/null \
  && rm -rf /var/lib/apt/lists/*
# This MinGW looks for three functions in kernel32.dll, where no Windows has them, and Windows then refuses the
# library. A copy without them leaves them to libsynchronization.a, which names the right DLL.
# https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitonaddress
RUN mkdir /windows && cp /usr/x86_64-w64-mingw32/lib/libkernel32.a /windows/ \
  && x86_64-w64-mingw32-nm -A /windows/libkernel32.a 2>/dev/null \
    | sed -nE 's/^[^:]+:([^:]+):.* T (WaitOnAddress|WakeByAddress(Single|All))$/\1/p' \
    | xargs x86_64-w64-mingw32-ar d /windows/libkernel32.a
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --quiet --profile minimal --default-toolchain none

ENV PATH=/root/.cargo/bin:$PATH \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc

COPY build.sh smoke.c /
CMD ["/build.sh"]
