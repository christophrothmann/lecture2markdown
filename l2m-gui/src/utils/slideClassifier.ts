export interface SlideContentMetrics {
  text: string;
  imageCount: number;
  vectorComplexity: number;
  shadingCount: number;
}

const MATH_SYMBOLS = /[∑∫∂√≈≠≤≥∈∀∃λμσθωΔ∇]/gu;

export function classifySlideContent({
  text,
  imageCount,
  vectorComplexity,
  shadingCount,
}: SlideContentMetrics): boolean {
  const normalizedText = text.trim();
  const mathCount = normalizedText.match(MATH_SYMBOLS)?.length ?? 0;

  // Prefer the vision route when a slide has any meaningful visual or formula signal.
  return (
    mathCount >= 2 ||
    imageCount > 0 ||
    vectorComplexity >= 30 ||
    shadingCount > 0
  );
}

export interface SlideRenderProfile {
  maxWidth: number;
  scaleMultiplier: number;
  quality: number;
}

export const SLIDE_RENDER_PROFILES: Record<'visual' | 'text', SlideRenderProfile> = {
  visual: {
    maxWidth: 2048,
    scaleMultiplier: 2.0,
    quality: 0.92,
  },
  text: {
    maxWidth: 1200,
    scaleMultiplier: 1.5,
    quality: 0.78,
  },
};

export function getSlideRenderProfile(isVisual: boolean): SlideRenderProfile {
  return isVisual ? SLIDE_RENDER_PROFILES.visual : SLIDE_RENDER_PROFILES.text;
}

export function computeRenderTargetWidth(
  baseWidth: number,
  profile: Pick<SlideRenderProfile, 'maxWidth' | 'scaleMultiplier'>
): number {
  return Math.min(profile.maxWidth, Math.max(800, baseWidth * profile.scaleMultiplier));
}
