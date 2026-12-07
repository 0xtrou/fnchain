import { CopyButton } from "@/components/CopyButton";
import { installPrompt } from "@/lib/install-prompt";

/** One-click copy of the install prompt, for pasting into any agent. */
export function InstallPrompt() {
  const prompt = installPrompt();
  return (
    <div className="install-prompt">
      <div className="install-prompt-text">
        <span className="install-prompt-label">Paste into your agent</span>
        <span className="mono install-prompt-line">{prompt.split("\n")[0]} {prompt.split("\n")[1]?.slice(2)}</span>
      </div>
      <CopyButton text={prompt} label="Copy prompt" className="btn sm dark" event="install_prompt_copied" />
    </div>
  );
}
