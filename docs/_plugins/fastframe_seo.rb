# frozen_string_literal: true

require 'json'

# Adjusts what the theme's SEO step (jekyll-vitepress-theme) wrote for each
# page, after it ran:
#
# - a search title that already names fastframe (the home page's, the crate
#   pages' "...: fastframe-tray") is kept as it is, instead of getting
#   " | fastframe" after it a second time;
# - the home page and each crate page describe the code as well as the page:
#   a schema.org SoftwareSourceCode node joins the theme's structured data,
#   with the crates as parts of fastframe.
module FastframeDocs
  module Seo
    module_function

    REPOSITORY = 'https://github.com/crmne/fastframe'
    PLATFORMS = 'Linux, macOS, Windows'
    LICENSE = 'https://opensource.org/licenses/MIT'
    KEYWORDS = 'egui, Rust GUI, desktop app, system tray, notifications, self-update'

    def apply(item)
      seo = item.data['_seo']
      return unless seo.is_a?(Hash)

      page_title = seo['page_title'].to_s
      seo['title'] = page_title if page_title.match?(/fastframe/i)

      node = code_node(item, seo)
      seo['json_ld'] = with_node(seo['json_ld'], node) if node && seo['json_ld']
    end

    def code_node(item, seo)
      site = item.site
      root = "#{site.config['url']}#{site.config['baseurl']}/"
      home_id = "#{root}#software"
      if item.url == '/'
        crates = site.collections.fetch('crates').docs.filter_map do |doc|
          doc.data['keywords'] && { '@id' => "#{root}#{doc.data['title']}/#software" }
        end
        return base(seo).merge(
          '@id' => home_id, 'name' => 'fastframe', 'url' => root,
          'codeRepository' => REPOSITORY, 'keywords' => KEYWORDS,
          'version' => site.config.dig('jekyll_vitepress', 'version', 'value'),
          'hasPart' => crates
        ).compact
      end
      return nil unless item.respond_to?(:collection) && item.collection&.label == 'crates' && item.data['keywords']

      name = item.data['title']
      base(seo).merge(
        '@id' => "#{root}#{name}/#software", 'name' => name, 'url' => seo['canonical_url'],
        'codeRepository' => "#{REPOSITORY}/tree/main/crates/#{name}",
        'keywords' => item.data['keywords'].join(', '),
        'isPartOf' => { '@id' => home_id }
      )
    end

    def base(seo)
      {
        '@type' => 'SoftwareSourceCode',
        'description' => seo['description'],
        'programmingLanguage' => 'Rust',
        'runtimePlatform' => PLATFORMS,
        'license' => LICENSE,
        'author' => { '@type' => 'Person', 'name' => 'Carmine Paolino', 'url' => 'https://paolino.me' }
      }
    end

    # The theme's JSON-LD with one more node in its graph, escaped as the
    # theme escapes it for a <script> element.
    def with_node(json_ld, node)
      data = JSON.parse(json_ld)
      data['@graph'] << node
      JSON.generate(data).gsub('<', '\\u003c').gsub('>', '\\u003e').gsub('&', '\\u0026')
    rescue JSON::ParserError
      json_ld
    end
  end
end

# After the theme's own pre_render hooks, which build `_seo`.
%i[documents pages].each do |owner|
  Jekyll::Hooks.register owner, :pre_render, priority: :low do |item, payload|
    FastframeDocs::Seo.apply(item)
    payload['page']['_seo'] = item.data['_seo'] if payload['page'].is_a?(Hash) && item.data['_seo']
  end
end
