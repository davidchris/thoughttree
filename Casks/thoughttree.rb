# frozen_string_literal: true

cask "thoughttree" do
  version "0.7.3"
  sha256 "a328e6a64e75570e7c8714a2658d2a8e27caacbdad0a36ce6ffe5bd95d2fd435"

  url "https://github.com/davidchris/thoughttree/releases/download/v#{version}/ThoughtTree_#{version}_aarch64.dmg"
  name "ThoughtTree"
  desc "Explore branching conversations with AI models"
  homepage "https://github.com/davidchris/thoughttree"

  depends_on arch: :arm64
  depends_on macos: :monterey

  app "ThoughtTree.app"
end
