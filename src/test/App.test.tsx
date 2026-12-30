import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";

describe("SOLARIS Workspace UI", () => {
  it("renders brand header, offline status indicator, and starter tab", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("SOLARIS")).toBeInTheDocument();
    });
    expect(screen.getByText(/OFFLINE-FIRST/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Send/i })).toBeInTheDocument();
  });

  it("opens command palette via Ctrl+Shift+P", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("SOLARIS")).toBeInTheDocument();
    });
    fireEvent.keyDown(window, { key: "P", ctrlKey: true, shiftKey: true });
    expect(screen.getByPlaceholderText(/Type a command/i)).toBeInTheDocument();
  });

  it("switches to Settings view and toggles Light/Dark theme", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("SOLARIS")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTitle("Settings"));
    expect(screen.getByText("Network, TLS & Global Proxy")).toBeInTheDocument();
    fireEvent.click(screen.getByTitle("Toggle Dark / Light Theme"));
    expect(document.documentElement.classList.contains("light")).toBe(true);
  });
});
