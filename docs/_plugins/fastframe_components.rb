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

      parsed = stories.filter_map do |path|
        story = parse(File.read(path))
        [path, story] if story
      end
      overview(site, collection, root, parsed.length)
      site.data['component_browser'] = browser(site, parsed.map(&:last))
      parsed.each do |path, story|
        add(site, collection, path, root, story, order.index(File.basename(path, '.rs')) || order.length)
      end
    end

    # The components in the groups _data/component_groups.yml gives them, for
    # the home page's component browser: each group's title and its stories'
    # names, slugs and descriptions. A story no group names goes under
    # "More", so a new component shows up before it has a group.
    def browser(site, stories)
      by_slug = stories.to_h { |story| [story['slug'], story] }
      listed = []
      groups = Array(site.data['component_groups']).map do |group|
        entries = Array(group['stories']).filter_map do |slug|
          story = by_slug[slug]
          Jekyll.logger.warn 'fastframe:', "component_groups.yml names #{slug}, which is not a story" unless story
          listed << slug
          story&.slice('name', 'slug', 'description')
        end
        { 'title' => group['title'], 'components' => entries }
      end
      rest = stories.reject { |story| listed.include?(story['slug']) }
      unless rest.empty?
        Jekyll.logger.warn 'fastframe:', "No group in component_groups.yml lists #{rest.map { |s| s['slug'] }.join(', ')}"
        groups << { 'title' => 'More', 'components' => rest.map { |story| story.slice('name', 'slug', 'description') } }
      end
      groups.reject { |group| group['components'].empty? }
    end

    APPS = { 'solco' => 'Solco', 'spotifast' => 'Spotifast', 'zapfast' => 'ZapFast', 'tonepush' => 'TonePush' }.freeze

    # The title a component page has in search results: what it is, and that
    # it is for egui. App-specific stories name their app, so two stories of
    # one name keep apart.
    def search_title(story)
      app = APPS[story['slug'].split('-').first]
      return "#{story['name']}: an egui test app | fastframe-ui" if story['slug'].start_with?('test-')
      return "#{story['name']} from #{app}, for egui | fastframe-ui" if app

      "#{story['name']} for egui | fastframe-ui"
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
        'seo' => { 'title' => search_title(story) },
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

    def overview(site, collection, root, count)
      path = File.join(root, 'gallery/src/stories/mod.rs')
      doc = Jekyll::Document.new(path, site: site, collection: collection)
      doc.content = html(site, <<~MARKDOWN)
        #{full_frame('fastframe-ui gallery')}

        # Gallery

        The whole gallery is above: pick a component on its left, and a look and a theme at its top; light or dark follows this page. [`fastframe-ui`](/fastframe-ui/) draws a full set of components with egui, with variants, sizes and JSON theme files. Everything here is the real thing, compiled to WebAssembly from the gallery's own Rust and running in your browser. Each component's page shows it running, then the code for each example.

        ## Looks and themes

        A look decides how components are drawn: their shapes, sizes, spacing and type. A theme decides their colours. Any look takes any theme.

        | Look | What it is |
        | :--- | :--- |
        | fastframe | The default: the desktop look the apps share, with pill buttons and raised surfaces, laid out as macOS is. Stone greys. |
        | Signal | Spaced as fastframe is, with its own spinner and dial. Warm greys. |
        | shadcn | shadcn/ui's look. Neutral greys. |
        | Studio | The denser, darker one: smaller controls, flat groups split by hairlines, cyan on what is on. Cool greys. |

        21 theme files (Catppuccin, Gruvbox, Tokyo Night, Solarized and the rest) come with the crate, each in light and dark.

        ## Test apps

        Made-up apps built only from fastframe-ui's public API, on synthetic content, to check how components sit together. Open one on its own in a look:

        | App | fastframe | Signal | shadcn | Studio |
        | :--- | :--- | :--- | :--- | :--- |
        #{test_app_rows}

        Run it natively with `cargo run -p fastframe-gallery`, pass a story's name, such as `cargo run -p fastframe-gallery -- button`, or open a test app in a window of its own: `cargo run -p fastframe-gallery -- app mail --look fastframe --dark`.
      MARKDOWN
      doc.data.merge!(
        'layout' => 'default',
        'title' => 'Gallery',
        'description' => "#{count} egui components and examples running in your browser, each beside its Rust code: " \
                         'buttons, tables, dialogs, a code editor, a diff viewer and more.',
        'seo' => { 'title' => 'egui examples: every fastframe-ui component, running live' },
        'permalink' => '/components/',
        'nav_order' => 1,
        'render_with_liquid' => false
      )
      collection.docs << doc
    end

    TEST_APPS = %w[mail settings music tracker code chat admin notes].freeze
    LOOKS = [%w[fastframe fastframe], %w[signal Signal], %w[shadcn shadcn], %w[studio Studio]].freeze

    # One table row a test app: a link to it alone in each look, at the
    # browser gallery's ?story= and ?look=.
    def test_app_rows
      TEST_APPS.map do |app|
        links = LOOKS.map { |slug, name| "[#{name}](/gallery/?story=test-#{app}&look=#{slug})" }
        "| #{app.capitalize} | #{links.join(' | ')} |"
      end.join("\n")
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

    # The whole gallery, filling the window under the site's header. The
    # stylesheet hides the sidebar on the page that has one.
    def full_frame(title)
      <<~HTML.strip
        <div class="ff-gallery-full" markdown="0">
        <iframe class="ff-story-frame" title="#{CGI.escapeHTML(title)}" data-query="" data-fixed="true"></iframe>
        <noscript>The live gallery needs JavaScript and WebGL.</noscript>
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
