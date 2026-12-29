import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import KindleSettingsSheet from "./KindleSettingsSheet.svelte";

const view = {
  settings: {
    kindle_address: "reader@kindle.com",
    smtp_host: "smtp.example.com",
    smtp_port: 465,
    smtp_user: "me@example.com",
  },
  has_password: true,
};

describe("KindleSettingsSheet", () => {
  it("rejects a non-@kindle.com address before calling onsave", async () => {
    const onsave = vi.fn();
    render(KindleSettingsSheet, { props: { view: null, onsave, ontest: vi.fn(), onclose: vi.fn() } });
    await fireEvent.input(screen.getByPlaceholderText("you@kindle.com"), {
      target: { value: "me@gmail.com" },
    });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("Kindle address must end in @kindle.com"),
    );
    expect(onsave).not.toHaveBeenCalled();
  });

  it("saves the draft settings and password", async () => {
    const onsave = vi.fn().mockResolvedValue(undefined);
    render(KindleSettingsSheet, { props: { view, onsave, ontest: vi.fn(), onclose: vi.fn() } });
    const password = document.querySelector('input[type="password"]') as HTMLInputElement;
    await fireEvent.input(password, { target: { value: "app-password" } });
    await fireEvent.click(screen.getByText("Save"));
    await waitFor(() => expect(onsave).toHaveBeenCalled());
    expect(onsave).toHaveBeenCalledWith(view.settings, "app-password");
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("Saved"));
  });

  it("tests the draft connection rather than the stored one", async () => {
    const ontest = vi.fn().mockResolvedValue(undefined);
    render(KindleSettingsSheet, { props: { view, onsave: vi.fn(), ontest, onclose: vi.fn() } });
    await fireEvent.click(screen.getByText("Test connection"));
    await waitFor(() => expect(ontest).toHaveBeenCalled());
    expect(ontest).toHaveBeenCalledWith(view.settings, null);
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain("SMTP connection succeeded"),
    );
  });

  it("shows the test failure", async () => {
    const ontest = vi.fn().mockRejectedValue("could not connect to the SMTP server");
    render(KindleSettingsSheet, { props: { view, onsave: vi.fn(), ontest, onclose: vi.fn() } });
    await fireEvent.click(screen.getByText("Test connection"));
    await waitFor(() =>
      expect(screen.getByRole("alert").textContent).toContain("could not connect"),
    );
  });
});
