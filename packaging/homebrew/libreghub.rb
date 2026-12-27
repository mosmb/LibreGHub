# Replace placeholder SHA-256 values with the release SHA256SUMS.txt entries before publishing to a tap.
class Libreghub < Formula
  desc "Native Rust open-source replacement for Logitech G HUB over USB HID++ 2.0"
  homepage "https://github.com/mosmb/LibreGHub"
  version "0.6.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-macos-arm64"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-cli-macos-arm64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-probe-macos-arm64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end
    end

    on_intel do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-macos-x86_64"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-cli-macos-x86_64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-probe-macos-x86_64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-aarch64"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-cli-linux-aarch64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-probe-linux-aarch64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end
    end

    on_intel do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-x86_64"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-cli-linux-x86_64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.0/libreghub-probe-linux-x86_64"
        sha256 "0000000000000000000000000000000000000000000000000000000000000000"
      end
    end
  end

  def install
    suffix = if OS.mac?
               Hardware::CPU.arm? ? "macos-arm64" : "macos-x86_64"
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
