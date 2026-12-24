# frozen_string_literal: true

require_relative "lib/packed_arena/version"

Gem::Specification.new do |spec|
  spec.name = "packed_arena"
  spec.version = PackedArena::VERSION
  spec.authors = ["Lucas Carlson"]
  spec.summary = "Bounded native structural expression arenas"
  spec.description = "Compact native expression storage and bounded structural rewrites, shared with Lucash."
  spec.license = "MIT"
  spec.homepage = "https://github.com/lucash-org/packed-arena"
  spec.metadata = {
    "source_code_uri" => "https://github.com/lucash-org/packed-arena/tree/v#{spec.version}",
    "bug_tracker_uri" => "https://github.com/lucash-org/packed-arena/issues",
    "rubygems_mfa_required" => "true"
  }
  spec.required_ruby_version = ">= 3.1"
  spec.required_rubygems_version = ">= 3.4"
  spec.files = Dir["Cargo.toml", "LICENSE", "README.md", "src/**/*.rs", "lib/**/*.rb",
                   "ext/packed_arena_native/{Cargo.toml,Cargo.lock}",
                   "ext/packed_arena_native/src/**/*.rs"].sort
  spec.require_paths = ["lib"]
  spec.extensions = ["ext/packed_arena_native/Cargo.toml"]
end
