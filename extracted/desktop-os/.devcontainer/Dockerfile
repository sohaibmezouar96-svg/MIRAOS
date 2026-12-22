FROM debian:trixie

ENV DEBIAN_FRONTEND=noninteractive

# Keep the image small; the project build tools are installed by the
# idempotent cloud setup script after the Codespace is created.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git sudo \
    && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --shell /bin/bash --uid 1000 codespace \
    && printf 'codespace ALL=(ALL) NOPASSWD:ALL\n' > /etc/sudoers.d/codespace \
    && chmod 0440 /etc/sudoers.d/codespace

USER codespace
