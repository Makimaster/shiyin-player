import { expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ClockPanel from "../ClockPanel.vue";

it("renders the retro pixel clock card with live status, time and date", () => {
  const wrapper = mount(ClockPanel);
  expect(wrapper.text()).toContain("LIVE FEED");
  expect(wrapper.text()).toContain("SYNC");
  expect(wrapper.get("[data-clock-time]").text()).toMatch(/^\d{2}:\d{2}$/);
  expect(wrapper.text()).toMatch(/\d{4}年\d{1,2}月\d{1,2}日/);
  wrapper.unmount();
});
