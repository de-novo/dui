export const manifest = {
  routes: [
    { id: "/(app)", page: { layouts: [0, 1], leaf: 2 } },
    { id: "/(app)/users", page: { layouts: [0, 1], leaf: 3 } },
    { id: "/(app)/users/[id]", page: { layouts: [0, 1], leaf: 4 } },
  ],
};
