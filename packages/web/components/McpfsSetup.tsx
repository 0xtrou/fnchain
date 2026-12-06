import { CodeBlock, Step } from "@/components/docs/Setup";
import { mcpfsPhases, phaseScript } from "@/lib/mcpfs";

/** mcpfs setup (ADR-034) as numbered steps, one copyable block each. */
export function McpfsSetup() {
  return (
    <div className="dsteps">
      {mcpfsPhases().map((p, i) => (
        <Step key={p.id} n={i + 1} id={p.id} title={p.title} purpose={p.purpose}>
          <CodeBlock code={phaseScript(p)} />
        </Step>
      ))}
    </div>
  );
}
