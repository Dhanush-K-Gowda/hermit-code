from settings import get_timeout
def deadline(now):
    return now + get_timeout()
def backoff(attempt):
    return get_timeout() * (2 ** attempt) / 10
