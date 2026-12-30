import { describe, expect, it } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { shortMethodLabel } from "../types/solaris";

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

  it("creates a new tab with Ctrl+N and cycles tabs with Ctrl+Tab", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("SOLARIS")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByTitle("Collections"));
    fireEvent.keyDown(window, { key: "n", ctrlKey: true });
    expect(screen.getByText("Untitled Request")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Tab", ctrlKey: true });
    expect(screen.getByDisplayValue(/jsonplaceholder\.typicode\.com/i)).toBeInTheDocument();
  });

  it("supports Bulk Edit mode in Headers tab and preserves duplicates", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByText("SOLARIS")).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole("button", { name: /^Headers/i }));
    fireEvent.click(screen.getByRole("button", { name: /Bulk Edit/i }));
    const textarea = screen.getByPlaceholderText(/Accept: application\/json/i);
    fireEvent.change(textarea, {
      target: { value: "X-Custom: one\nX-Custom: two\n// X-Disabled: skip" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Key-Value Edit/i }));
    expect(screen.getAllByDisplayValue("X-Custom")).toHaveLength(2);
  });

  it("formats compact HTTP method badges cleanly", () => {
    expect(shortMethodLabel("DELETE")).toBe("DEL");
    expect(shortMethodLabel("OPTIONS")).toBe("OPT");
    expect(shortMethodLabel("PATCH")).toBe("PTCH");
    expect(shortMethodLabel("GET")).toBe("GET");
  });
});
