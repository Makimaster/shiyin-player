import { mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import { describe, expect, it } from "vitest";
import TopBar from "../TopBar.vue";

describe("TopBar", () => {
  it("renders the animated SVG logo inline", () => {
    const wrapper = mount(TopBar, {
      global: {
        plugins: [createPinia()],
      },
    });

    const logo = wrapper.get(".shiyin-logo-animated");

    expect(logo.find("svg").exists()).toBe(true);
    expect(logo.find("animate").exists()).toBe(true);
  });

  it("uses the larger transparent brand mark", () => {
    const wrapper = mount(TopBar, {
      global: {
        plugins: [createPinia()],
      },
    });

    const logoSvg = wrapper.get(".shiyin-logo-animated").html();

    expect(wrapper.get(".shiyin-logo-animated").classes()).toContain("w-8");
    expect(wrapper.get(".font-display").classes()).toContain("text-lg");
    expect(logoSvg).not.toContain('fill="#060a14"');
    expect(logoSvg).toContain('font-size="48"');
  });
});
