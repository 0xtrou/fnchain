# Fnchain reference

## Tools

| Tool | Use |
|---|---|
| `list_resources` | Search resources by `query`, filter by `chain`. Start here. |
| `list_resource_actions` | Actions of one `resource`, with tier, credits and live majors. |
| `get_resource_action_schema` | Schemas, example, credits and errors of one action. |
| `invoke_resource_action` | Call one action with `payload`. Costs credits on success only. |

## Resources

| URI | Content |
|---|---|
| `fnchain://catalog` | Every live API with its endpoint and credits. |
| `fnchain://api/<api-id>` | One API: what it does, endpoint, credits, schemas, example, errors. |
| `fnchain://pricing` | Plans, credits per tier, benefits and draw odds. |
| `fnchain://errors` | Every error code with its status, retry rule and fix. |

## Names

- An API id is `<chain>.<area>.<action>`, for example `evm.tx.decode`.
- The resource is the id without its last part (`evm.tx`); the action is the last part (`decode`).

## Versions

Each major is a separate product. Minor and patch releases stay backward compatible. Pass `version` to pin a major; results carry `_meta.api_version`, and `_meta.deprecation` or `_meta.sunset` when a major is being retired.

## Error object

```json
{ "type": "invalid_input", "code": "evm.invalid_hex", "message": "Field tx must be 0x-prefixed hex.",
  "field": "tx", "fix": "Send 0x-prefixed hex.", "docs": "/docs/errors/evm.invalid_hex",
  "retryable": false }
```

`type` is the broad class. `code` is stable: branch on it.

## HTTP

The same APIs answer on the deployment's API origin (`$FNCHAIN_API_ORIGIN`) with `Authorization: Bearer <API key>`. Pin a major with the `Fnchain-Version` header. Responses carry `X-Credits-Used`, `X-Credits-Remaining` and `X-Feedback-Url`.
