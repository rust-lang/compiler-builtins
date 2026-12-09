ARG IMAGE=ubuntu:stonking-20261117.1
FROM $IMAGE

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    clang \
    gcc \
    libc6-dev

ENV BUILD_ONLY=1
