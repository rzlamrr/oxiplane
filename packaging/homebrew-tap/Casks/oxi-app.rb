cask "oxi-app" do
  # Filled from the first signed Oxiplane release by scripts/bump-oxi.py.
  version "PENDING"
  sha256 "PENDING"

  url "https://github.com/rzlamrr/oxiplane/releases/download/v#{version}/oxi-macos-aarch64.zip"
  name "Oxiplane"
  desc "Unofficial Telegram client"
  homepage "https://oxi.rzlamrr.my.id/"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "Oxiplane.app"
  binary "#{appdir}/Oxiplane.app/Contents/MacOS/oxi"

  zap trash: [
    "~/Library/Application Support/id.my.rzlamrr.Oxiplane",
    "~/Library/Caches/id.my.rzlamrr.Oxiplane",
    "~/Library/Preferences/id.my.rzlamrr.oxi.plist",
    "~/Library/Saved Application State/id.my.rzlamrr.oxi.savedState",
  ]
end
