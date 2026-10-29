# Frozen Fedora release repository, not rolling updates. Refresh this digest and
# repository/tool pins together after reviewing security updates.
FROM fedora:43@sha256:a651ddf48ea28a06ed4e1e6519f51c9f47e7a5a138722ade87369b8fbb7e5b42
ARG ARCH=x64
SHELL ["/bin/bash", "-euo", "pipefail", "-c"]
# Use release media (immutable package versions), verifying Fedora RPM signatures.
# Explicit URLs avoid mutable mirror/update selections and host native libraries.
RUN printf '[release]\nname=Fedora 43 release\nbaseurl=https://dl.fedoraproject.org/pub/fedora/linux/releases/43/Everything/x86_64/os/\nenabled=1\ngpgcheck=1\ngpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-fedora-43-x86_64\n[source]\nname=Fedora 43 sources\nbaseurl=https://dl.fedoraproject.org/pub/fedora/linux/releases/43/Everything/source/tree/\nenabled=0\ngpgcheck=1\ngpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-fedora-43-x86_64\n' > /etc/yum.repos.d/ctp.repo; \
    case "$ARCH" in x64) bits=64 ;; x86) bits=32 ;; *) exit 2 ;; esac; \
    dnf --repo=release install -y curl ca-certificates python3 make gcc pkgconf-pkg-config tar xz \
      mingw${bits}-gcc mingw${bits}-gcc-c++ mingw${bits}-gtk4 \
      mingw${bits}-SDL2 mingw${bits}-SDL2_image mingw${bits}-SDL2_ttf mingw${bits}-SDL2_mixer; \
    mkdir -p /opt/sources; \
    rpm -qa --qf '%{NAME}\n' 'mingw*' | sort > /opt/native-packages.txt; \
    cd /opt/sources; \
    xargs -r dnf --repo=release,source download --srpm < /opt/native-packages.txt; \
    rpm -qa --qf '%{NEVRA}\n' | sort > /opt/native-versions.txt; \
    dnf clean all
ENV CARGO_HOME=/opt/cargo RUSTUP_HOME=/opt/rustup
ENV PATH=/opt/cargo/bin:$PATH
RUN curl --fail --location --retry 4 https://static.rust-lang.org/rustup/archive/1.28.2/x86_64-unknown-linux-gnu/rustup-init -o /tmp/rustup-init; \
    echo '20a06e644b0d9bd2fbdbfd52d42540bdde820ea7df86e92e533c073da0cdd43c  /tmp/rustup-init' | sha256sum -c -; \
    chmod +x /tmp/rustup-init; \
    case "$ARCH" in x64) target=x86_64-pc-windows-gnu ;; x86) target=i686-pc-windows-gnu ;; esac; \
    /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain 1.86.0 --target "$target"; \
    rm /tmp/rustup-init
COPY ffmpeg.sh /opt/build/ffmpeg.sh
RUN bash /opt/build/ffmpeg.sh "$ARCH"
# Native schema compiler writes portable GVariant data, not Windows code.
RUN dnf --repo=release install -y glib2; dnf clean all; command -v glib-compile-schemas
COPY . /opt/build/
ENV CTP_WINDOWS_ARCH=$ARCH
WORKDIR /work
ENTRYPOINT ["bash", "/opt/build/compile.sh"]
