import { defineStore } from "pinia";
import { ref } from "vue";
import { listTracks, scanLibrary, searchLocal, onLibraryUpdated, importTracks, removeTrackFromLibrary, deleteTrackToTrash } from "@/services/bridge";
import type { Track } from "@/types";

export const useLibraryStore = defineStore("library", () => {
  const tracks = ref<Track[]>([]), total = ref(0), loading = ref(false), query = ref(""), error = ref(false);
  let revision = 0;
  async function refresh(scan = false) {
    const id = ++revision;
    loading.value = true;
    error.value = false;
    try {
      if (scan) await scanLibrary();
      const q = query.value.trim();
      const page = await listTracks(0, 2000);
      const results = q ? (await searchLocal({ query: q, limit: 2000 })).tracks : [...page.tracks];
      if (!q) {
        while (id === revision && results.length < page.total) {
          const next = await listTracks(results.length, 2000);
          if (!next.tracks.length) break;
          results.push(...next.tracks);
        }
      }
      if (id === revision) { tracks.value = results; total.value = page.total; }
    } catch { if (id === revision) error.value = true; }
    finally { if (id === revision) loading.value = false; }
  }
  function search(value: string) { query.value = value; return refresh(); }
  function subscribe() { return onLibraryUpdated(() => { void refresh(); }); }
  async function importFiles(paths: string[]) {
    const result = await importTracks(paths);
    await refresh();
    return result;
  }
  async function removeTrack(trackId: string, trash: boolean) {
    const removed = await (trash ? deleteTrackToTrash(trackId) : removeTrackFromLibrary(trackId));
    if (removed) await refresh();
    return removed;
  }
  return { tracks, total, loading, query, error, refresh, search, subscribe, importFiles, removeTrack };
});
