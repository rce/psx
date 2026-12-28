FROM rust:1.99.1-trixie

RUN apt-get update \
  && apt-get install --yes --no-install-recommends libsdl2-dev \
  && rm -rf /var/lib/apt/lists/*
