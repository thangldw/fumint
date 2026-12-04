# Homebrew formula. This repository doubles as a tap:
#
#   brew tap thangldw/fumint https://github.com/thangldw/fumint
#   brew install --HEAD fumint
#
# After a release is tagged, add the `url` and `sha256` of its source archive below so that
# a plain `brew install fumint` works.
class Fumint < Formula
  desc "Offline grammar and style checker for Vietnamese, Japanese and English"
  homepage "https://github.com/thangldw/fumint"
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
