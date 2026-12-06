import { describe, expect, it } from 'bun:test';
import {
  classifySlideContent,
  computeRenderTargetWidth,
  getSlideRenderProfile,
  SLIDE_RENDER_PROFILES,
} from './slideClassifier';

describe('classifySlideContent', () => {
  it('routes text-heavy slides without visual content to the text model', () => {
    expect(
      classifySlideContent({
        text: 'A detailed slide with paragraphs and bullet points.',
        imageCount: 0,
        vectorComplexity: 0,
        shadingCount: 0,
      })
    ).toBe(false);
  });

  it('routes slides containing even one image to the vision model', () => {
    expect(
      classifySlideContent({
        text: 'A text-heavy slide'.repeat(30),
        imageCount: 1,
        vectorComplexity: 0,
        shadingCount: 0,
      })
    ).toBe(true);
  });

  it('routes slides containing at least two mathematical symbols to the vision model', () => {
    expect(
      classifySlideContent({
        text: '∑ ∫',
        imageCount: 0,
        vectorComplexity: 0,
        shadingCount: 0,
      })
    ).toBe(true);
  });

  it('routes formula-dense slides to the vision model', () => {
    expect(
      classifySlideContent({
        text: '∑ ∫ ∂ √ ≈',
        imageCount: 0,
        vectorComplexity: 0,
        shadingCount: 0,
      })
    ).toBe(true);
  });

  it('routes complex vector diagrams to the vision model', () => {
    expect(
      classifySlideContent({
        text: 'Components and relationships',
        imageCount: 0,
        vectorComplexity: 80,
        shadingCount: 0,
      })
    ).toBe(true);
  });

  it('routes shading to the vision model', () => {
    expect(
      classifySlideContent({
        text: 'A text-heavy slide'.repeat(30),
        imageCount: 0,
        vectorComplexity: 0,
        shadingCount: 1,
      })
    ).toBe(true);
  });
});

describe('adaptive slide render profiles', () => {
  it('selects higher resolution and quality for visual slides than text slides', () => {
    const visual = getSlideRenderProfile(true);
    const text = getSlideRenderProfile(false);

    expect(visual).toEqual(SLIDE_RENDER_PROFILES.visual);
    expect(text).toEqual(SLIDE_RENDER_PROFILES.text);
    expect(visual.maxWidth).toBeGreaterThan(text.maxWidth);
    expect(visual.quality).toBeGreaterThan(text.quality);
  });

  it('caps target width per profile while preserving minimum readability', () => {
    const visual = getSlideRenderProfile(true);
    const text = getSlideRenderProfile(false);

    expect(computeRenderTargetWidth(960, visual)).toBe(1920);
    expect(computeRenderTargetWidth(1280, visual)).toBe(2048);
    expect(computeRenderTargetWidth(960, text)).toBe(1200);
    expect(computeRenderTargetWidth(400, text)).toBe(800);
  });
});
