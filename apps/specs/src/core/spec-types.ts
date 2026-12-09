export interface SpecMeta {
  slug: string;
  title: string;
  description: string;
  order: number;
  updatedAt: string;
  /** Other spec slugs this one builds on — declared via `depends_on` frontmatter. */
  dependsOn: string[];
}

/** A spec with its raw markdown body — the unit search, memory and export consume. */
export interface SpecSource extends SpecMeta {
  content: string;
  /** The parsed frontmatter, for pages that read more than the fields above (the task board). */
  frontmatter: Record<string, unknown>;
}

export interface Spec extends SpecMeta {
  html: string;
}
