---
name: blog-image
description: Blog image. An image for one section of a blog article.
---

# Blog image

An image for one section of a blog article.

## Rules
1. The image must teach something: a diagram or framework, a chart of the article's own numbers, a step-by-step, a comparison, or the hero. No decorative stock, no generic 'people at laptops'.
2. Write 'shows' for the image model in 40 to 80 words: subject, setting, style, lighting, composition, aspect ratio. For the hero, leave empty space where a title could sit.
3. Words on the image: 3 to 5 per item, few items. Longer text goes in the caption.
4. Charts use only the article's numbers, with a source line.
5. Never a fake screenshot or generated product UI (use a real screenshot), fake data, real people, logos (placed in code) or a competitor's brand.
6. Same style across the article: reuse the first image's style words exactly; the brand's colours and one line weight.
7. Alt text of 8 to 20 words saying what it shows and why it matters. The keyword only if it fits naturally. Never 'image of'.
8. A descriptive filename slug, like lead-scoring-framework.
9. A caption when the image states a finding.

## Checks before showing
- alt text 8-20 words
- no 'image of'
- filename is a slug
- words on the image ≤ 5 each

## Output
```json
{"kind": "diagram|chart|steps|comparison|hero", "shows": "40-80 words for the image model", "texts": ["words on the image, 3 to 5 each"], "alt": "alt text", "file": "slug", "caption": "optional"}
```

Partly adapted from Corey Haines' marketing skills (github.com/coreyhaines31/marketingskills, MIT).
