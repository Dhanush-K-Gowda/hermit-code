def final_price(subtotal):
    if subtotal >= 500:
        rate = 0.20
    elif subtotal >= 100:
        rate = 0.10
    else:
        rate = 0.0
    return round(subtotal * (1 - rate), 2)
