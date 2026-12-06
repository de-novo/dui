import { lazy } from "react";
import { createBrowserRouter, Navigate, type RouteObject } from "react-router";
import { AdminGate, routeElement, SessionGate } from "@/components/RouteChrome";
import { ReportsLayout } from "@/layouts/ReportsLayout";
import { RootLayout } from "@/layouts/RootLayout";
import { SettingsLayout } from "@/layouts/SettingsLayout";
import { WorkspaceLayout } from "@/layouts/WorkspaceLayout";
import { AdminOverviewPage, QuotasPage } from "@/pages/AdminPages";
import {
  BillingOverviewPage,
  InvoicesPage,
  PaymentMethodsPage,
  UsagePage,
} from "@/pages/BillingPages";
import {
  CatalogArchivePage,
  CatalogCategoriesPage,
  CatalogDetailPage,
  CatalogIndexPage,
  CatalogTagsPage,
} from "@/pages/CatalogPages";
import {
  CompletedOrdersPage,
  OpenOrdersPage,
  OrderDetailPage,
  OrdersIndexPage,
  ReturnsOrdersPage,
} from "@/pages/OrdersPages";
import { LoginPage, ResetPasswordPage, SignupPage, StatusPage } from "@/pages/PublicPages";
import { ReportsOverviewPage, ScheduledReportsPage } from "@/pages/ReportsPages";
import { ProfileSettingsPage, SecuritySettingsPage, TeamSettingsPage } from "@/pages/SettingsPages";
import { ActivityPage, NotificationsPage, WorkspaceOverviewPage } from "@/pages/WorkspacePages";

const LazyAnalyticsPage = lazy(() => import("@/pages/LazyAnalyticsPage"));
const LazyExportsPage = lazy(() => import("@/pages/LazyExportsPage"));
const LazyApiKeysPage = lazy(() => import("@/pages/LazyApiKeysPage"));
const LazyWebhooksPage = lazy(() => import("@/pages/LazyWebhooksPage"));
const LazyIntegrationsPage = lazy(() => import("@/pages/LazyIntegrationsPage"));
const LazyAuditLogPage = lazy(() => import("@/pages/LazyAuditLogPage"));

export const routes: RouteObject[] = [
  {
    path: "/",
    element: <RootLayout />,
    children: [
      { index: true, element: <Navigate to="/workspace" replace /> },
      { path: "home", element: <Navigate to="/workspace" replace /> },
      { path: "login", element: routeElement(<LoginPage />) },
      { path: "signup", element: routeElement(<SignupPage />) },
      { path: "reset-password", element: routeElement(<ResetPasswordPage />) },
      { path: "status", element: <StatusPage /> },
      { path: "legacy/orders", element: <Navigate to="/workspace/orders" replace /> },
      {
        path: "settings/general",
        element: <Navigate to="/workspace/settings/profile" replace />,
      },
      {
        path: "workspace",
        element: (
          <SessionGate>
            <WorkspaceLayout />
          </SessionGate>
        ),
        children: [
          { index: true, element: routeElement(<WorkspaceOverviewPage />) },
          {
            path: "activity",
            element: (
              <SessionGate>
                <ActivityPage />
              </SessionGate>
            ),
          },
          {
            path: "notifications",
            element: routeElement(
              <SessionGate>
                <NotificationsPage />
              </SessionGate>,
            ),
          },
          {
            path: "catalog",
            children: [
              { index: true, element: routeElement(<CatalogIndexPage />) },
              { path: "categories", element: routeElement(<CatalogCategoriesPage />) },
              { path: "tags", element: routeElement(<CatalogTagsPage />) },
              { path: "archive", element: routeElement(<CatalogArchivePage />) },
              { path: ":itemId", element: routeElement(<CatalogDetailPage />) },
            ],
          },
          {
            path: "orders",
            children: [
              { index: true, element: routeElement(<OrdersIndexPage />) },
              { path: "open", element: routeElement(<OpenOrdersPage />) },
              { path: "completed", element: routeElement(<CompletedOrdersPage />) },
              { path: "returns", element: routeElement(<ReturnsOrdersPage />) },
              { path: ":orderId", element: routeElement(<OrderDetailPage />) },
            ],
          },
          {
            path: "billing",
            children: [
              { index: true, element: routeElement(<BillingOverviewPage />) },
              { path: "invoices", element: routeElement(<InvoicesPage />) },
              { path: "payment-methods", element: routeElement(<PaymentMethodsPage />) },
              { path: "usage", element: routeElement(<UsagePage />) },
            ],
          },
          {
            path: "reports",
            element: <ReportsLayout />,
            children: [
              { index: true, element: routeElement(<ReportsOverviewPage />) },
              {
                path: "analytics",
                element: routeElement(
                  <SessionGate>
                    <LazyAnalyticsPage />
                  </SessionGate>,
                ),
              },
              {
                path: "exports",
                element: routeElement(
                  <SessionGate>
                    <LazyExportsPage />
                  </SessionGate>,
                ),
              },
              { path: "scheduled", element: routeElement(<ScheduledReportsPage />) },
            ],
          },
          {
            path: "settings",
            element: <SettingsLayout />,
            children: [
              { index: true, element: routeElement(<ProfileSettingsPage />) },
              { path: "profile", element: routeElement(<ProfileSettingsPage />) },
              { path: "security", element: routeElement(<SecuritySettingsPage />) },
              { path: "team", element: routeElement(<TeamSettingsPage />) },
              { path: "api-keys", element: routeElement(<LazyApiKeysPage />) },
              { path: "webhooks", element: routeElement(<LazyWebhooksPage />) },
              { path: "integrations", element: routeElement(<LazyIntegrationsPage />) },
            ],
          },
          {
            path: "admin",
            children: [
              {
                index: true,
                element: routeElement(
                  <AdminGate>
                    <AdminOverviewPage />
                  </AdminGate>,
                ),
              },
              {
                path: "audit-log",
                element: routeElement(
                  <AdminGate>
                    <LazyAuditLogPage />
                  </AdminGate>,
                ),
              },
              {
                path: "quotas",
                element: routeElement(
                  <AdminGate>
                    <QuotasPage />
                  </AdminGate>,
                ),
              },
            ],
          },
        ],
      },
    ],
  },
];

export const router = createBrowserRouter(routes);
