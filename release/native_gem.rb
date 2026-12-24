# frozen_string_literal: true

require "fileutils"
require "rubygems/package"
require "tmpdir"

source, platform, output, *libraries = ARGV
abort "usage: native_gem.rb SOURCE_GEM PLATFORM OUTPUT_DIRECTORY LIBRARY_ROOT/ABI/LIBRARY..." if libraries.empty?

output = File.expand_path(output)
package = Gem::Package.new(source)
abis = libraries.map { |library| Gem::Version.new(File.basename(File.dirname(library))) }.sort

Dir.mktmpdir do |staging|
  package.extract_files(staging)
  native = libraries.map do |library|
    relative = "lib/packed_arena_native/#{File.basename(File.dirname(library))}/#{File.basename(library)}"
    FileUtils.mkdir_p(File.dirname(File.join(staging, relative)))
    FileUtils.cp(library, File.join(staging, relative))
    relative
  end

  specification = package.spec.dup
  specification.platform = Gem::Platform.new(platform)
  specification.extensions = []
  specification.files = specification.files.grep(%r{\A(lib/|LICENSE|README)}) + native
  specification.required_ruby_version = [">= #{abis.first}", "< #{abis.last.segments.first}.#{abis.last.segments[1] + 1}.dev"]
  specification.required_rubygems_version = ">= 3.3.22"

  FileUtils.mkdir_p(output)
  Dir.chdir(staging) { Gem::Package.build(specification, false, false, File.join(output, specification.file_name)) }
end
