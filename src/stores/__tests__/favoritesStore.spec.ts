import { describe, it, expect, beforeEach } from "vitest";
import { setActivePinia, createPinia } from "pinia";
import { useFavoritesStore } from "@/stores/favoritesStore";

beforeEach(() => {
  localStorage.clear();
  setActivePinia(createPinia());
});

const track = { id: "t1", title: "晴天", author: "周杰伦", url: "/x/1", source: "local" } as any;

describe("favoritesStore", () => {
  it("addTrack 存入元信息并可读回", () => {
    const s = useFavoritesStore();
    s.addTrack(track);
    expect(s.isFavorite("t1")).toBe(true);
    expect(s.entries[0].title).toBe("晴天");
  });

  it("迁移旧的纯字符串格式", () => {
    localStorage.setItem("shiyin.favorites", JSON.stringify(["old1", "old2"]));
    setActivePinia(createPinia());
    const s = useFavoritesStore();
    expect(s.isFavorite("old1")).toBe(true);
    expect(s.entries.find((e) => e.id === "old1")?.title).toBe("");
  });

  it("toggle 移除", () => {
    const s = useFavoritesStore();
    s.addTrack(track);
    s.toggle(track);
    expect(s.isFavorite("t1")).toBe(false);
  });
});
