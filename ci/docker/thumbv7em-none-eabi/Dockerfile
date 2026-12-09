ARG IMAGE=ubuntu:stonking-20261117.1
FROM $IMAGE

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    gcc \
    gcc-arm-none-eabi \
    libc6-dev \
    picolibc-arm-none-eabi
ENV BUILD_ONLY=1
