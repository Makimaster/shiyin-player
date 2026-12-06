import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import CommandInput from "../CommandInput.vue";

describe("CommandInput", () => {
  it("uses the native textarea caret so the cursor follows typed text", () => {
    const wrapper = mount(CommandInput);
    const textarea = wrapper.get("textarea");

    expect(textarea.attributes("style") || "").not.toContain("caret-color: transparent");
    expect(wrapper.findComponent({ name: "BlockCursor" }).exists()).toBe(false);
  });
});
