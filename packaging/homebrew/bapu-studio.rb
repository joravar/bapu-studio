# Homebrew Cask for Bapu Studio.
#
# This file lives here for reference/version-control, but Homebrew taps must live in a repo
# literally named "homebrew-<tapname>". To make `brew install` work for users, either:
#
#   (a) Create a new repo named "homebrew-bapu-studio" under this account, copy this file into
#       it at Casks/bapu-studio.rb, then users run:
#         brew tap joravar/bapu-studio
#         brew install --cask bapu-studio
#
#   (b) Skip the tap repo and let people install directly from this file's raw URL:
#         brew install --cask https://raw.githubusercontent.com/joravar/bapu-studio/main/packaging/homebrew/bapu-studio.rb
#
# Update `version` and both `sha256` digests on every release (from SHA256SUMS.txt).
cask "bapu-studio" do
  version "2.0.2"

  on_arm do
    sha256 "025ac4110deaf39ef1ead6f112af239c117d8d68981cf80044fd945e32f13acc"
    url "https://github.com/joravar/bapu-studio/releases/download/v#{version}/Bapu-Studio-macos-arm64.dmg"
  end

  on_intel do
    sha256 "0e465b650f5c5a460239546589c2e3ebe1956201d97a03e5a4bc60e71e0d8283"
    url "https://github.com/joravar/bapu-studio/releases/download/v#{version}/Bapu-Studio-macos-x64.dmg"
  end

  name "Bapu Studio"
  desc "Pure-Rust native developer cockpit for APIs, 33 database engines, streams, and secrets"
  homepage "https://joravar.github.io/bapu-studio/"

  depends_on macos: ">= :big_sur"

  app "Bapu Studio.app"

  zap trash: [
    "~/Library/Application Support/dev.bapustudio.Bapu-Studio",
    "~/Library/Application Support/Bapu Studio",
    "~/Library/Preferences/dev.bapustudio.app.plist",
    "~/Library/Saved Application State/dev.bapustudio.app.savedState",
  ]
end
