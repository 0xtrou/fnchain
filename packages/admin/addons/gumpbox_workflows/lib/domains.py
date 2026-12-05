"""Pure helpers to validate and resolve a stored workflow domain. No odoo imports.

A stored domain is the text of a Python list, for example
``[("status", "=", "past_due"), ("lead_id.date_last_stage_update", "<", "@days_ago:3")]``.
It is parsed with ``ast.literal_eval`` only, then checked term by term.
"""
import ast
import datetime
import re

MAX_TEXT = 2000
MAX_TERMS = 30
MAX_STR = 200
MAX_LIST = 50
LOGIC = {"&", "|", "!"}
OPERATORS = {
    "=", "!=", "<", "<=", ">", ">=", "in", "not in", "like", "not like",
    "ilike", "not ilike", "=like", "=ilike",
}
FIELD_PATH = re.compile(r"^[a-z_][a-z0-9_]*(\.[a-z_][a-z0-9_]*){0,3}$")
PLACEHOLDER = re.compile(r"^@(days_ago|days_ahead):(\d{1,5})$")
DATETIME_FORMAT = "%Y-%m-%d %H:%M:%S"


class DomainError(ValueError):
    """The stored domain is not a safe domain."""


def _check_scalar(value):
    if value is None or isinstance(value, (bool, int, float)):
        return
    if isinstance(value, str):
        if len(value) > MAX_STR:
            raise DomainError("string value is too long")
        return
    raise DomainError("value type %s is not allowed" % type(value).__name__)


def _check_value(value):
    if isinstance(value, (list, tuple)):
        if len(value) > MAX_LIST:
            raise DomainError("list value is too long")
        for item in value:
            _check_scalar(item)
        return
    _check_scalar(value)


def parse_domain(text):
    """Return the domain as a list of operators and (field, operator, value) tuples.

    Raises DomainError for anything that is not a plain list of simple terms.
    """
    if not isinstance(text, str):
        raise DomainError("domain must be text")
    text = text.strip()
    if not text:
        return []
    if len(text) > MAX_TEXT:
        raise DomainError("domain text is too long")
    try:
        parsed = ast.literal_eval(text)
    except (ValueError, SyntaxError, MemoryError, RecursionError, TypeError) as exc:
        raise DomainError("domain is not a literal list: %s" % exc) from exc
    if not isinstance(parsed, list):
        raise DomainError("domain must be a list")
    if len(parsed) > MAX_TERMS:
        raise DomainError("domain has too many terms")
    result = []
    for term in parsed:
        if isinstance(term, str):
            if term not in LOGIC:
                raise DomainError("unknown logic operator %r" % term)
            result.append(term)
            continue
        if not isinstance(term, (tuple, list)) or len(term) != 3:
            raise DomainError("each term must be (field, operator, value)")
        field, operator, value = term
        if not isinstance(field, str) or not FIELD_PATH.match(field):
            raise DomainError("field name %r is not allowed" % (field,))
        if not isinstance(operator, str) or operator not in OPERATORS:
            raise DomainError("operator %r is not allowed" % (operator,))
        _check_value(value)
        result.append((field, operator, value))
    if result and isinstance(result[-1], str):
        raise DomainError("domain ends with a logic operator")
    return result


def resolve_placeholders(domain, now):
    """Replace "@days_ago:N" and "@days_ahead:N" values with a datetime string.

    `now` is a naive UTC datetime. The domain is not changed in place.
    """
    resolved = []
    for term in domain:
        if isinstance(term, str):
            resolved.append(term)
            continue
        field, operator, value = term
        if isinstance(value, str):
            match = PLACEHOLDER.match(value)
            if match:
                delta = datetime.timedelta(days=int(match.group(2)))
                moment = now - delta if match.group(1) == "days_ago" else now + delta
                value = moment.strftime(DATETIME_FORMAT)
        resolved.append((field, operator, value))
    return resolved
