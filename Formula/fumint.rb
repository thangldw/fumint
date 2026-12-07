# Homebrew formula. This repository doubles as a tap:
#
#   brew tap thangldw/fumint https://github.com/thangldw/fumint
#   brew install --HEAD fumint
#
# `brew install fumint` builds the tagged release; `--HEAD` builds main.
class Fumint < Formula
  desc "Offline grammar and style checker for Vietnamese, Japanese and English"
  homepage "https://github.com/thangldw/fumint"
  url "https://github.com/thangldw/fumint/archive/refs/tags/v0.1.1.tar.gz"
  sha256 "98ca24406b27d2428c50826bba23bf0cf59d9486ed6e4ac4949381a19a347b69"
  license "Apache-2.0"
  head "https://github.com/thangldw/fumint.git", branch: "main"

  depends_on "rust" => :build

  def install
    # Installs `fumint` and the language server `fumint-ls`.
    system "cargo", "install", *std_cargo_args, "--features", "lsp"
  end

  test do
    (testpath/"t.txt").write("Sách cuả tôi.\n")
    assert_match "tone_placement", shell_output("#{bin}/fumint --no-config t.txt", 1)
  end
end
