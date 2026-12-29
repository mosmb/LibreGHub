# SHA-256 values verified against the v1.0.0 release SHA256SUMS.txt.
# macOS prebuilt binaries currently ship for Apple Silicon (arm64); Intel macOS users can build from source with Cargo.
class Libreghub < Formula
  desc "Native Rust open-source replacement for Logitech G HUB over USB HID++ 2.0"
  homepage "https://github.com/mosmb/LibreGHub"
  version "1.0.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-macos-arm64"
      sha256 "20ccf5fa7cd86e115b1c4b23d0cb4b891b1f9147ffe028088ca17a565a89e1a5"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-cli-macos-arm64"
        sha256 "ae8f7b20573c8103b421cc233c281108857232f21ef27e40e76cbd77bfe5c667"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-probe-macos-arm64"
        sha256 "2abdf98b6321f212294c768cc04a5e3ec443ed0b4cc521a4ae8d333bbf02d6cb"
      end
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-aarch64"
      sha256 "7cb15ffacbb618a1b274439112a90f25ad7ee178f374b935aec4f3c5cec0492e"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-cli-linux-aarch64"
        sha256 "d0d74bcf09210d7ac9621fd50ec739c1ee661ec4735a8bb09dc27486ca22b3ca"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-probe-linux-aarch64"
        sha256 "a12c9ec3c4f5db17c159db780714e70b21e32bad3f56944cb2c252e33cb1d3f9"
      end
    end

    on_intel do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-x86_64"
      sha256 "ffaf7a90906a2ab562bba433ecd464408e6d57eaa33c43e55354074e4d2727d6"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-cli-linux-x86_64"
        sha256 "aa3bbefae7a357710002f0297dceb0b8a826add4ffc46fc18d6ca5e14e2e65be"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v1.0.0/libreghub-probe-linux-x86_64"
        sha256 "eae46058aeda39d9e3d61c34c3c8051465dc45b9fe41df76bba94c3ed9e3b522"
      end
    end
  end

  def install
    suffix = if OS.mac?
               "macos-arm64"
             else
               Hardware::CPU.arm? ? "linux-aarch64" : "linux-x86_64"
             end

    bin.install "libreghub-#{suffix}" => "libreghub"
    resource("libreghub-cli").stage do
      bin.install "libreghub-cli-#{suffix}" => "libreghub-cli"
    end
    resource("libreghub-probe").stage do
      bin.install "libreghub-probe-#{suffix}" => "libreghub-probe"
    end
  end

  def caveats
    if OS.mac?
      <<~EOS
        Grant Input Monitoring permission to LibreGHub (or your terminal) in:
          System Settings -> Privacy & Security -> Input Monitoring
      EOS
    elsif OS.linux?
      <<~EOS
        Install 99-libreghub.rules into /etc/udev/rules.d/ for non-root USB HID++ access:
          sudo udevadm control --reload-rules && sudo udevadm trigger
      EOS
    end
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/libreghub-cli --version")
  end
end
