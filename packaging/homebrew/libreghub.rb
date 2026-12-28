# Prior v0.6.0 SHA-256 values retained until the v0.6.1 release SHA256SUMS.txt is tagged.
# macOS prebuilt binaries currently ship for Apple Silicon (arm64); Intel macOS users can build from source with Cargo.
class Libreghub < Formula
  desc "Native Rust open-source replacement for Logitech G HUB over USB HID++ 2.0"
  homepage "https://github.com/mosmb/LibreGHub"
  version "0.6.1"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-macos-arm64"
      sha256 "d406492be60fea48d54b40629c0df05b472f462fc634e51ef537bcbfeb5361f9"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-cli-macos-arm64"
        sha256 "75f5c0753c8dc552ff6c61c8f02f22ebafda1c1eef727cb2f606e7e27e38e63f"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-probe-macos-arm64"
        sha256 "920efe315208dd379ea6cb67b220f13036a0b2173b565dfa7ac88cd1bab45625"
      end
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-aarch64"
      sha256 "db7f118820bf11f8c49c14342d33d264596de06f88e7feb92c5ea5e695763c64"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-cli-linux-aarch64"
        sha256 "976e9a8459d90dc306765ae27038d972af94033ae6193a7b3b77d3cae42e5fd7"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-probe-linux-aarch64"
        sha256 "c8ef7af8de776a89aa1fab2c8dd1cdb469499850ccb23bbe46bea51885273b36"
      end
    end

    on_intel do
      url "https://github.com/mosmb/LibreGHub/releases/download/v#{version}/libreghub-linux-x86_64"
      sha256 "d0c93be329ee72d11c0b44f2e1cb7064166f1c49aaf609eb97b51caec41516b9"

      resource "libreghub-cli" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-cli-linux-x86_64"
        sha256 "3d0fa98402bcaddaa23c089051df3b9f12190b2a2f7ef5abee6d23486ea4b52e"
      end

      resource "libreghub-probe" do
        url "https://github.com/mosmb/LibreGHub/releases/download/v0.6.1/libreghub-probe-linux-x86_64"
        sha256 "bb44890d936d4a66960af81d0fb459a1eb36d61e988d9e420c1d3ad235ae78ff"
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
