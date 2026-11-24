# frozen_string_literal: true

require 'cgi'
require 'open3'

# Builds the Components pages from the gallery's stories, so each example is
# written once, in Rust, and always compiles:
#
# - one page per gallery/src/stories/<name>.rs, titled by its Story's name
#   and described by its description;
# - the running story itself, from the browser build of the gallery served
#   at /gallery/ (gallery/build-web.sh), in a frame that follows the site's
#   light or dark appearance and grows to the story's height;
# - after it, each section's code: what sits between `// docs:begin` and
#   `// docs:end` in that section.
#
# When the gallery has not been built into docs/gallery, the build tries
# gallery/build-web.sh once (it needs Rust, the wasm32 target and
# wasm-bindgen-cli); without it the pages still build, with a note where
# the story would run.
module FastframeDocs
  module Components
    module_function

    REPOSITORY = 'https://github.com/crmne/fastframe'
    STORY = /name:\s*"(?<name>[^"]+)",\s*slug:\s*"(?<slug>[^"]+)",\s*description:\s*"(?<description>(?:[^"\\]|\\.)*)"/m
    SECTION = /section\(\s*ui,\s*"(?<title>[^"]+)"/
    SNIPPET = %r{^[ \t]*// docs:begin[^\n]*\n(?<code>.*?)^[ \t]*// docs:end}m

    def apply(site)
      root = File.expand_path('..', site.source)
      stories = Dir[File.join(root, 'gallery/src/stories/*.rs')].reject { |path| path.end_with?('/mod.rs') }
      return if stories.empty?

      ensure_gallery(site, root)
      collection = site.collections.fetch('components')
      order = story_order(File.join(root, 'gallery/src/stories/mod.rs'))

      overview(site, collection, root)
      stories.each do |path|
        story = parse(File.read(path))
        next unless story

        add(site, collection, path, root, story, order.index(File.basename(path, '.rs')) || order.length)
      end
    end

    # The order of the gallery's `ALL` list: module names.
    def story_order(mod_rs)
      return [] unless File.exist?(mod_rs)

      list = File.read(mod_rs)[/const ALL: &\[Story\] = &\[(.*?)\];/m, 1].to_s
      list.scan(/(\w+)::STORY/).flatten
    end

    # The story's name, slug and description, and its sections in order with
    # the code each one shows.
    def parse(source)
      header = STORY.match(source)
      return nil unless header

      sections = []
      source.scan(/#{SECTION}.*?(?=#{SECTION}|\z)/m) do
        block = Regexp.last_match(0)
        title = block[SECTION, :title]
        code = block.scan(SNIPPET).map { |(snippet)| dedent(snippet) }
        sections << [title, code.join("\n")] unless code.empty?
      end
      {
        'name' => header[:name],
        'slug' => header[:slug],
        'description' => header[:description].gsub('\\"', '"'),
        'sections' => sections
      }
    end

    def dedent(code)
      lines = code.lines
      indent = lines.reject { |line| line.strip.empty? }.map { |line| line[/\A[ \t]*/].length }.min || 0
      lines.map { |line| line.strip.empty? ? "\n" : line[indent..] }.join.rstrip
    end

    def add(site, collection, path, root, story, order)
      doc = Jekyll::Document.new(path, site: site, collection: collection)
      doc.content = html(site, page(story, path.delete_prefix("#{root}/")))
      doc.data.merge!(
        'layout' => 'default',
        'title' => story['name'],
        'description' => story['description'],
        'permalink' => "/components/#{story['slug']}/",
        'nav_order' => order + 2,
        'render_with_liquid' => false
      )
      collection.docs << doc
    end

    def page(story, relative)
      sections = story['sections'].map do |title, code|
        "## #{title}\n\n```rust\n#{code}\n```\n"
      end
      <<~MARKDOWN
        #{story['description']}

        #{frame(story['slug'], story['name'])}

        #{sections.join("\n")}
        The story above is [#{relative}](#{REPOSITORY}/blob/main/#{relative}), running in your browser. Every snippet on this page is cut from it.
      MARKDOWN
    end

    def overview(site, collection, root)
      path = File.join(root, 'gallery/src/stories/mod.rs')
      doc = Jekyll::Document.new(path, site: site, collection: collection)
      doc.content = html(site, <<~MARKDOWN)
        [`fastframe-ui`](/fastframe-ui/) draws gpui-kit's components with egui: the same variants, sizes and theme colours, and every gpui-kit theme file. Each page shows the component running (compiled to WebAssembly from the gallery's own Rust), then the code for each example.

        The whole gallery, with its theme picker:

        #{frame(nil, 'fastframe-ui gallery', height: 720)}

        Run it natively with `cargo run -p fastframe-gallery`, or pass a story's name, such as `cargo run -p fastframe-gallery -- button`.
      MARKDOWN
      doc.data.merge!(
        'layout' => 'default',
        'title' => 'Gallery',
        'description' => 'Every fastframe-ui component, running in the browser.',
        'permalink' => '/components/',
        'nav_order' => 1,
        'render_with_liquid' => false
      )
      collection.docs << doc
    end

    # The pages' sources are Rust files, which Jekyll would not convert by
    # their extension, so the Markdown is converted here.
    def html(site, markdown)
      site.find_converter_instance(Jekyll::Converters::Markdown).convert(markdown)
    end

    # A frame running the gallery: one story when `slug` is given, sized to
    # the story's height, which the gallery posts to the page.
    def frame(slug, title, height: 320)
      query = slug ? "story=#{CGI.escape(slug)}" : ''
      <<~HTML.strip
        <div class="ff-story" markdown="0">
        <iframe class="ff-story-frame" title="#{CGI.escapeHTML(title)}" data-query="#{query}" data-fixed="#{slug ? 'false' : 'true'}" style="width:100%;height:#{height}px;border:1px solid var(--vp-c-divider);border-radius:8px;background:transparent" loading="lazy"></iframe>
        <noscript>The live story needs JavaScript and WebGL.</noscript>
        </div>
      HTML
    end

    def ensure_gallery(site, root)
      gallery = File.join(site.source, 'gallery', 'index.html')
      return if File.exist?(gallery)

      script = File.join(root, 'gallery', 'build-web.sh')
      Jekyll.logger.info 'fastframe:', 'Building the component gallery for the browser'
      output, status = Open3.capture2e(script, File.join(site.source, 'gallery'))
      if status.success?
        # Built after Jekyll listed the site's files, so add them by hand.
        Dir[File.join(site.source, 'gallery', '*')].each do |file|
          site.static_files << Jekyll::StaticFile.new(site, site.source, 'gallery', File.basename(file))
        end
        return
      end

      Jekyll.logger.warn 'fastframe:', "The gallery did not build, so its stories will not run:\n#{output.lines.last(15).join}"
    end
  end
end

Jekyll::Hooks.register :site, :post_read, priority: :high do |site|
  FastframeDocs::Components.apply(site) if site.collections.key?('components')
end
