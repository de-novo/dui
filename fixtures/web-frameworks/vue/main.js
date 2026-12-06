import { createApp } from "vue";
import { createRouter, createWebHistory, RouterView } from "vue-router";
import HomePage from "./src/pages/index.vue";
import NightsPage from "./src/pages/nights/index.vue";
import PerseidPage from "./src/pages/nights/perseid.vue";
import "../screen.css";

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/", component: HomePage },
    { path: "/nights", component: NightsPage },
    { path: "/nights/perseid", component: PerseidPage },
  ],
});
createApp(RouterView).use(router).mount("#app");
