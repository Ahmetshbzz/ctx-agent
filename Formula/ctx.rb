class Ctx < Formula
  desc "Live codebase intelligence for AI coding agents"
  homepage "https://github.com/Ahmetshbzz/ctx-agent"
  url "https://github.com/Ahmetshbzz/ctx-agent/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  license "Apache-2.0"
  head "https://github.com/Ahmetshbzz/ctx-agent.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "ctx", shell_output("#{bin}/ctx --help")
  end
end
