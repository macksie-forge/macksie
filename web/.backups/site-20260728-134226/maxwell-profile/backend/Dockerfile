FROM python:3.13-alpine

WORKDIR /app

COPY app.py /app/app.py

RUN chmod 0555 /app/app.py

ENV PYTHONDONTWRITEBYTECODE=1
ENV PYTHONUNBUFFERED=1
ENV PROFILE_HOST=0.0.0.0
ENV PROFILE_PORT=8000
ENV PROFILE_DATA_DIR=/data
ENV PROFILE_SEED_PATH=/seed/profile.json

EXPOSE 8000

HEALTHCHECK --interval=15s --timeout=4s --retries=5 \
  CMD python -c \
  "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/status', timeout=3).read()" \
  || exit 1

CMD ["python", "/app/app.py"]
