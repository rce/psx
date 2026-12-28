FROM rust:1.99.1-trixie

RUN apt-get update \
  && apt-get install --yes --no-install-recommends libsdl2-dev \
  && rm -rf /var/lib/apt/lists/*

ARG PCSX_REARMED_COMMIT=e18c57469424764a191275868fa292da5899cb42
RUN git init --quiet /pcsx_rearmed \
  && cd /pcsx_rearmed \
  && git fetch --quiet --depth 1 https://github.com/libretro/pcsx_rearmed "$PCSX_REARMED_COMMIT" \
  && git checkout --quiet FETCH_HEAD \
  && git submodule update --quiet --init --recursive --depth 1 \
  && make -f Makefile.libretro platform=rpi3_64 -j "$( nproc )"
