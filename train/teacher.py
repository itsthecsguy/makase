"""Calls to the teacher model, an OpenAI-style server on the training box."""

import json
import os
import time
import urllib.request

URL = os.environ.get("TEACHER_URL", "http://127.0.0.1:8090/v1/chat/completions")


def ask(system, user, schema, temperature, max_tokens=900, tries=4):
    """One reply as parsed JSON that fits `schema`, or None if the server keeps failing."""
    body = json.dumps({
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        "temperature": temperature,
        "top_p": 0.95,
        "max_tokens": max_tokens,
        "response_format": {"type": "json_schema", "json_schema": {"name": "reply", "strict": True, "schema": schema}},
    }).encode()
    for attempt in range(tries):
        try:
            request = urllib.request.Request(URL, body, {"Content-Type": "application/json"})
            with urllib.request.urlopen(request, timeout=180) as response:
                reply = json.load(response)
            return json.loads(reply["choices"][0]["message"]["content"])
        except Exception as error:  # A bad reply is retried, then skipped. One lost call does not matter.
            last = error
            time.sleep(1 + attempt * 2)
    print("teacher gave up:", last, flush=True)
    return None
