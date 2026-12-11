ARG IMAGE=ubuntu:26.10
FROM $IMAGE

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    gcc \
    gcc-sparc64-linux-gnu \
    libc6-dev \
    libc6-dev-sparc64-cross \
    qemu-user

ENV TOOLCHAIN_PREFIX=sparc64-linux-gnu-
ENV CARGO_TARGET_SPARC64_UNKNOWN_LINUX_GNU_LINKER="$TOOLCHAIN_PREFIX"gcc \
    CARGO_TARGET_SPARC64_UNKNOWN_LINUX_GNU_RUNNER=qemu-sparc64 \
    AR_sparc64_unknown_linux_gnu="$TOOLCHAIN_PREFIX"ar \
    CC_sparc64_unknown_linux_gnu="$TOOLCHAIN_PREFIX"gcc \
    QEMU_LD_PREFIX=/usr/sparc64-linux-gnu
