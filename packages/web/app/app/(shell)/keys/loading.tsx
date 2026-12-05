import { PageHeadSkeleton, SkeletonRoot, TableCardSkeleton } from "@/components/Skeleton";

export default function KeysLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="API keys" bare />
      <TableCardSkeleton
        title="API keys"
        sub="For servers, bots and CI. Agents in Claude or ChatGPT sign in with MCP instead."
        action={91}
        rows={4}
        cols={[
          { h: "Name", w: 90 },
          { h: "Key", w: 130 },
          { h: "Mode", kind: "badge" },
          { h: "Created", w: 82 },
          { h: "Last used", w: 100 },
          { h: "Actions", kind: "actions", hidden: true },
        ]}
      />
    </SkeletonRoot>
  );
}
